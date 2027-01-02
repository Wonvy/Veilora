//! The program people install: a window and a tray icon around the server, which is a program of
//! its own so that it can be updated and restarted without them.
#![windows_subsystem = "windows"]
mod host;
mod updates;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode, WindowsEnableMode};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

use host::{Handle, Host, log};
use updates::{PUBLIC_KEY, SERVER, Versions};

const MAC: bool = cfg!(target_os = "macos");

struct Shell {
    home: PathBuf,
    port: u16,
    zh: bool,
    hidden: bool,
    server: Handle,
    /// Set once the server has answered for the first time.
    started: AtomicBool,
    download: Mutex<PathBuf>,
}
impl Shell {
    fn t(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.zh { zh } else { en }
    }
    fn address(&self) -> String {
        format!("http://localhost:{}", self.port)
    }
}

fn main() {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let port = env("PORT").and_then(|p| p.parse().ok()).unwrap_or(5210);
    let args: Vec<String> = std::env::args().collect();
    let hidden = args.iter().any(|a| a == "--hidden");
    let zh = sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("zh"));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if app.state::<Shell>().started.load(Ordering::SeqCst) {
                open_window(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // External links are handed to the browser by on_new_window / on_navigation below; the plugin's
        // JS click handler calls plugin:opener|open_url, which the page is deliberately not permitted to invoke.
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .invoke_handler(tauri::generate_handler![autostart])
        .setup(move |app| {
            // For tests: keeps everything away from the real data.
            let home = env("VEILORA_HOME").map(PathBuf::from).unwrap_or(app.path().data_dir()?.join("Veilora"));
            fs::create_dir_all(home.join("data"))?;
            app.manage(Shell { home, port, zh, hidden, server: Handle::default(), started: false.into(), download: Default::default() });
            #[cfg(target_os = "macos")]
            if hidden {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }
            let app = app.handle().clone();
            std::thread::spawn(move || run_server(&app));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the program window");
    app.run(|app, event| match event {
        // Closing the last window is not quitting.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(s) = app.try_state::<Shell>() {
                s.server.quit();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } if app.state::<Shell>().started.load(Ordering::SeqCst) => open_window(app),
        _ => {}
    });
}

fn run_server(app: &AppHandle) {
    let s = app.state::<Shell>();
    let versions = std::env::current_exe().and_then(|exe| Versions::new(&s.home, exe.with_file_name(SERVER), veilora_server::VERSION, PUBLIC_KEY));
    let versions = match versions {
        Ok(v) => v,
        Err(e) => return give_up(app, &e.to_string()),
    };
    let mut host = Host::new(&s.home, s.port, versions, s.server.clone());
    if let Err(code) = host.start() {
        return give_up(app, &code);
    }
    s.started.store(true, Ordering::SeqCst);
    first_auto_start(&s);
    if let Err(e) = tray(app) {
        log(&s.home, &format!("tray: {e}"));
    }
    if !s.hidden {
        open_window(app);
    }
    let code = host.watch(
        || {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.reload();
            }
        },
        || app.exit(0),
    );
    give_up(app, &code);
}

fn give_up(app: &AppHandle, code: &str) {
    let s = app.state::<Shell>();
    if s.server.quitting() {
        return;
    }
    log(&s.home, &format!("give up: {code}"));
    let port = if s.zh { format!("端口 {} 已被其他程序占用，Veilora 无法启动。如果之前用 start.bat 启动过，请先关闭那个窗口。", s.port) } else { format!("Port {} is used by another program, so Veilora cannot start. If you started it with start.bat before, close that window first.", s.port) };
    let text = if code == "port" { &port } else { s.t("Veilora 无法启动。你的数据没有改动。", "Veilora could not start. Your data has not been changed.") };
    let quit = app.dialog().message(text).title("Veilora").kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(s.t("退出", "Quit").into(), s.t("查看日志", "Show log").into())).blocking_show();
    if !quit {
        let _ = app.opener().reveal_item_in_dir(s.home.join("veilora.log"));
    }
    app.exit(1);
}

fn auto_start() -> Option<AutoLaunch> {
    let mut exe = std::env::current_exe().ok()?;
    if MAC {
        exe = exe.canonicalize().ok()?;
    }
    AutoLaunchBuilder::new().set_app_name("Veilora").set_app_path(exe.to_str()?).set_args(&["--hidden"])
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent).set_windows_enable_mode(WindowsEnableMode::CurrentUser).build().ok()
}
/// A program built for development must not put itself into the login items.
const INSTALLED: bool = !cfg!(debug_assertions);

/// The host has to run for the others to connect, so it starts with the computer unless someone turns that off.
fn first_auto_start(s: &Shell) {
    // Named after the question that earlier versions asked; whoever answered it keeps their answer.
    let done = s.home.join("asked-autostart");
    if !INSTALLED || done.exists() || std::env::var_os("VEILORA_HOME").is_some() {
        return;
    }
    // A Mac may open the program from the disk image, which is gone after a restart.
    if MAC && std::env::current_exe().is_ok_and(|p| p.starts_with("/Volumes") || p.to_string_lossy().contains("/AppTranslocation/")) {
        return;
    }
    if set_auto(s, true) {
        let _ = fs::write(done, "");
    }
}
fn set_auto(s: &Shell, on: bool) -> bool {
    match auto_start().map(|a| if on { a.enable() } else { a.disable() }) {
        Some(Ok(())) => true,
        Some(Err(e)) => {
            log(&s.home, &format!("autostart: {e}"));
            false
        }
        None => false,
    }
}
/// For the settings page: changes it if asked to, and says how it is now. Nothing if it cannot be changed here.
#[tauri::command]
fn autostart(app: AppHandle, on: Option<bool>) -> Option<bool> {
    if !INSTALLED {
        return None;
    }
    if let Some(on) = on {
        set_auto(&app.state::<Shell>(), on);
    }
    let now = is_auto();
    if let Some(item) = app.try_state::<CheckMenuItem<tauri::Wry>>() {
        let _ = item.set_checked(now);
    }
    Some(now)
}
fn is_auto() -> bool {
    auto_start().is_some_and(|a| a.is_enabled().unwrap_or(false))
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let s = app.state::<Shell>();
    let item = |id: &str, zh, en| MenuItem::with_id(app, id, s.t(zh, en), true, None::<&str>);
    let auto = CheckMenuItem::with_id(app, "auto", s.t("开机自动启动", "Start at login"), INSTALLED, is_auto(), None::<&str>)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[
        &item("open", "打开 Veilora", "Open Veilora")?, &item("browser", "在浏览器中打开", "Open in browser")?, &line()?, &auto,
        &item("folder", "打开数据文件夹", "Open data folder")?, &line()?, &item("quit", "退出", "Quit")?,
    ])?;
    app.manage(auto);
    let icon = if MAC { tauri::include_image!("icons/trayTemplate@2x.png") } else { tauri::include_image!("icons/tray@2x.png") };
    let builder = TrayIconBuilder::with_id("main");
    let builder = if MAC { builder.icon_templated(icon) } else { builder.icon(icon) };
    builder.tooltip("Veilora").menu(&menu).show_menu_on_left_click(MAC)
        .on_menu_event(|app, e| {
            let s = app.state::<Shell>();
            match e.id().as_ref() {
                "open" => open_window(app),
                "browser" => drop(app.opener().open_url(s.address(), None::<&str>)),
                "folder" => drop(app.opener().open_path(s.home.join("data").to_string_lossy(), None::<&str>)),
                "auto" => {
                    set_auto(&s, !is_auto());
                    let _ = app.state::<CheckMenuItem<tauri::Wry>>().set_checked(is_auto());
                }
                "quit" => app.exit(0),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e
                && !MAC
            {
                open_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn open_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize().and_then(|_| w.show()).and_then(|_| w.set_focus());
        return;
    }
    // Windows cannot make a window from inside its own message handling.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = new_window(&app) {
            let s = app.state::<Shell>();
            log(&s.home, &format!("window: {e}"));
            // Without a working web view the ordinary browser does the same job.
            let _ = app.opener().open_url(s.address(), None::<&str>);
        }
    });
}

fn new_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let s = app.state::<Shell>();
    let address = Url::parse(&s.address()).map_err(|_| tauri::Error::WindowNotFound)?;
    let own = address.origin();
    let outside = |app: &AppHandle, url: &Url| {
        if ["http", "https", "tel", "mailto"].contains(&url.scheme()) {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
        }
    };
    let (a, b, c) = (app.clone(), app.clone(), app.clone());
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(address));
    #[cfg(windows)]
    let builder = builder.decorations(false).shadow(true).initialization_script(include_str!("frame.js"));
    // Lets a test look inside the window; not part of released programs.
    #[cfg(all(windows, debug_assertions))]
    let builder = match std::env::var("VEILORA_WEBVIEW_ARGS") {
        Ok(args) => builder.additional_browser_args(&args),
        Err(_) => builder,
    };
    let w = builder
        .title("Veilora").inner_size(1280.0, 840.0).min_inner_size(380.0, 520.0).center()
        .data_directory(s.home.join("webview")).zoom_hotkeys_enabled(true).disable_drag_drop_handler()
        .on_new_window(move |url, _| {
            outside(&a, &url);
            NewWindowResponse::Deny
        })
        .on_navigation(move |url| {
            let stay = url.origin() == own || ["blob", "about"].contains(&url.scheme());
            if !stay {
                outside(&b, url);
            }
            stay
        })
        .on_download(move |_, event| {
            let s = c.state::<Shell>();
            let mut last = s.download.lock().unwrap_or_else(|e| e.into_inner());
            match event {
                DownloadEvent::Requested { destination, .. } => {
                    if let Ok(dir) = c.path().download_dir() {
                        *destination = free_name(dir.join(destination.file_name().unwrap_or("veilora".as_ref())));
                    }
                    *last = destination.clone();
                }
                DownloadEvent::Finished { success: true, .. } => drop(c.opener().reveal_item_in_dir(&*last)),
                _ => {}
            }
            true
        })
        .build()?;
    let (win, app) = (w.clone(), app.clone());
    w.on_window_event(move |e| {
        let WindowEvent::CloseRequested { api, .. } = e else { return };
        api.prevent_close();
        let s = app.state::<Shell>();
        let hide = {
            let (win, app) = (win.clone(), app.clone());
            move || {
                let _ = win.hide();
                #[cfg(target_os = "macos")]
                let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let _ = app;
            }
        };
        let told = s.home.join("told-background");
        if told.exists() {
            return hide();
        }
        let _ = fs::write(told, "");
        app.dialog().message(s.t(
            "关闭窗口后，Veilora 仍在后台运行，其他设备可以继续访问。要完全退出，请右键点击任务栏图标，选择“退出”。",
            "Veilora keeps running in the background so other devices can still connect. To stop it, right-click its taskbar icon and choose Quit.",
        )).title("Veilora").parent(&win).buttons(MessageDialogButtons::OkCustom(s.t("知道了", "OK").into())).show(move |_| hide());
    });
    Ok(w)
}

/// Adds a number if the file is already there.
fn free_name(path: PathBuf) -> PathBuf {
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, end) = (part(path.file_stem()), part(path.extension()));
    let numbered = (1..1000).map(|n| path.with_file_name(if end.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{end}") }));
    std::iter::once(path.clone()).chain(numbered).find(|p| !p.exists()).unwrap_or(path)
}
