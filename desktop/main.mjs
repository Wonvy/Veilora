import { app, BrowserWindow, dialog, Menu, nativeImage, session, shell, Tray, utilityProcess } from 'electron'
import { appendFileSync, existsSync, mkdirSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { PUBLIC_KEY } from './key.mjs'
import { Versions } from './updates.mjs'

// For tests: keeps everything away from the real data.
if (process.env.VEILORA_HOME) app.setPath('userData', process.env.VEILORA_HOME)
if (!app.requestSingleInstanceLock()) app.exit(0)
app.setAppUserModelId('com.veilora.app')

const mac = process.platform === 'darwin', windows = process.platform === 'win32'
const home = app.getPath('userData'), data = join(home, 'data'), logFile = join(home, 'veilora.log')
const port = Number(process.env.PORT) || 5210
const address = `http://localhost:${port}`
const login = { path: process.execPath, args: ['--hidden'], ...(windows && { name: 'Veilora' }) }
const ZH = {
  open: '打开 Veilora', browser: '在浏览器中打开', auto: '开机自动启动', folder: '打开数据文件夹', quit: '退出',
  autoAsk: '开机时自动启动 Veilora？', autoNote: '这台电脑是主机，开机后需要运行 Veilora，其他电脑和手机才能访问。以后可以在任务栏或菜单栏图标里修改。', yes: '自动启动', no: '暂不',
  hidden: '关闭窗口后，Veilora 仍在后台运行，其他设备可以继续访问。要完全退出，请右键点击任务栏图标，选择“退出”。', ok: '知道了',
  port: `端口 ${port} 已被其他程序占用，Veilora 无法启动。如果之前用 start.bat 启动过，请先关闭那个窗口。`, crash: 'Veilora 无法启动。你的数据没有改动。', log: '查看日志',
}
const EN = {
  open: 'Open Veilora', browser: 'Open in browser', auto: 'Start at login', folder: 'Open data folder', quit: 'Quit',
  autoAsk: 'Start Veilora when this computer starts?', autoNote: 'This is the host computer: other computers and phones can only connect while Veilora is running. You can change this later from the tray or menu bar icon.', yes: 'Start automatically', no: 'Not now',
  hidden: 'Veilora keeps running in the background so other devices can still connect. To stop it, right-click its taskbar icon and choose Quit.', ok: 'OK',
  port: `Port ${port} is used by another program, so Veilora cannot start. If you started it with start.bat before, close that window first.`, crash: 'Veilora could not start. Your data has not been changed.', log: 'Show log',
}
let L = EN
let win = null, tray = null, child = null, quitting = false, switching = false, crashes = []
let versions, failedUpdate = ''

function log(text) {
  try {
    if (existsSync(logFile) && statSync(logFile).size > 2e6) writeFileSync(logFile, '')
    appendFileSync(logFile, `${new Date().toISOString()} ${String(text).trimEnd()}\n`)
  } catch { /* a full disk must not stop the app */ }
}

/** Starts the server and resolves once it answers. */
function start() {
  const { folder, version } = versions.current()
  log(`start ${version}`)
  return new Promise((resolve, reject) => {
    const me = utilityProcess.fork(join(folder, 'server.mjs'), [], {
      stdio: 'pipe', serviceName: 'Veilora Server',
      env: { ...process.env, PORT: String(port), VEILORA_DATA: data, VEILORA_UPDATES: join(home, 'versions'), VEILORA_UPDATE_FAILED: failedUpdate },
    })
    child = me
    me.stdout.on('data', log)
    me.stderr.on('data', log)
    const timer = setTimeout(() => { reject(Object.assign(new Error('timeout'), { code: 'timeout' })); me.kill() }, 90000)
    let ready = false, reason = 'exit'
    me.on('message', async (m) => {
      if (m.type === 'failed') reason = m.code
      if (m.type === 'install' && !switching) install(m.file)
      if (m.type === 'ready') {
        // Listening is not enough: the page itself has to load too.
        const good = await Promise.all(['/', '/api/boot'].map((p) => fetch(`http://127.0.0.1:${port}${p}`).then((r) => r.ok, () => false)))
        if (good.every(Boolean)) { ready = true; clearTimeout(timer); resolve() } else me.kill()
      }
    })
    me.on('exit', (code) => {
      clearTimeout(timer)
      log(`exit ${code}`)
      if (child === me) child = null
      if (!ready) reject(Object.assign(new Error(reason), { code: reason }))
      else if (!quitting && !switching) recover()
    })
  })
}

function stop() {
  const c = child
  if (!c) return Promise.resolve()
  return new Promise((done) => {
    const timer = setTimeout(() => c.kill(), 8000)
    c.once('exit', () => { clearTimeout(timer); done() })
    c.postMessage({ type: 'stop' })
  })
}

async function recover() {
  crashes = [...crashes.filter((t) => Date.now() - t < 300000), Date.now()]
  if (crashes.length > 5) return giveUp('crash')
  await new Promise((r) => setTimeout(r, 1500))
  if (!quitting && !switching) await start().then(() => win?.reload(), (e) => giveUp(e.code))
}

async function giveUp(code) {
  log(`give up: ${code}`)
  const { response } = await dialog.showMessageBox({ type: 'error', message: code === 'EADDRINUSE' ? L.port : L.crash, buttons: [L.quit, L.log], cancelId: 0 })
  if (response === 1) shell.showItemInFolder(logFile)
  app.quit()
}

async function install(file) {
  switching = true
  try {
    let version
    try {
      version = versions.unpack(file)
    } catch (e) {
      log(`update rejected: ${e.stack}`)
      child?.postMessage({ type: 'rejected', code: e.code?.startsWith('update_') ? e.code : 'update_failed' })
      return
    }
    log(`update to ${version}`)
    await stop()
    failedUpdate = ''
    try {
      versions.begin(version)
      await start()
      versions.confirm()
    } catch (e) {
      log(`update failed: ${e.stack}`)
      await stop()
      versions.rollback()
      failedUpdate = version
      await start()
    }
    win?.webContents.reloadIgnoringCache()
  } catch (e) {
    giveUp(e.code)
  } finally {
    switching = false
  }
}

const outside = (url) => { if (/^(https?|tel|mailto):/i.test(url)) shell.openExternal(url) }
function openWindow() {
  if (mac) app.dock?.show()
  if (win) { if (win.isMinimized()) win.restore(); win.show(); win.focus(); return }
  win = new BrowserWindow({ width: 1280, height: 840, minWidth: 380, minHeight: 520, title: 'Veilora', icon: join(import.meta.dirname, 'icons/icon.png'), backgroundColor: '#ffffff' })
  const page = win.webContents
  page.setWindowOpenHandler(({ url }) => (outside(url), { action: 'deny' }))
  page.on('will-navigate', (e) => { if (new URL(e.url).origin !== address) { e.preventDefault(); outside(e.url) } })
  page.on('context-menu', (_e, p) => {
    const items = p.isEditable ? ['cut', 'copy', 'paste', 'selectAll'] : p.selectionText ? ['copy'] : []
    if (items.length) Menu.buildFromTemplate(items.map((role) => ({ role }))).popup()
  })
  // The page may be asked for while the server is restarting.
  page.on('did-fail-load', (_e, code, _d, _u, main) => { if (main && code !== -3) setTimeout(() => win?.loadURL(address), 1000) })
  win.on('close', async (e) => {
    if (quitting) return
    e.preventDefault()
    const told = join(home, 'told-background')
    if (!existsSync(told)) {
      writeFileSync(told, '')
      await dialog.showMessageBox(win, { type: 'info', message: L.hidden, buttons: [L.ok] })
    }
    win?.hide()
    if (mac) app.dock?.hide()
  })
  win.on('closed', () => (win = null))
  win.loadURL(address)
}

const autoStart = () => app.getLoginItemSettings(login).openAtLogin
function setAutoStart(on) { app.setLoginItemSettings({ ...login, openAtLogin: on }); menu() }
function menu() {
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: L.open, click: openWindow }, { label: L.browser, click: () => shell.openExternal(address) }, { type: 'separator' },
    { label: L.auto, type: 'checkbox', checked: autoStart(), enabled: app.isPackaged, click: (i) => setAutoStart(i.checked) },
    { label: L.folder, click: () => shell.openPath(data) }, { type: 'separator' }, { label: L.quit, click: () => app.quit() },
  ]))
}

app.on('second-instance', openWindow)
app.on('activate', () => app.isReady() && tray && openWindow())
app.on('window-all-closed', () => {})
let stopped = false
app.on('before-quit', (e) => {
  quitting = true
  if (stopped) return
  e.preventDefault()
  stop().then(() => { stopped = true; app.exit(0) })
})

app.whenReady().then(async () => {
  if (/^zh/i.test(app.getLocale())) L = ZH
  mkdirSync(data, { recursive: true })
  if (!mac) Menu.setApplicationMenu(null)
  session.defaultSession.setPermissionRequestHandler((_w, permission, answer) => answer(['clipboard-sanitized-write', 'fullscreen'].includes(permission)))
  const builtin = app.isPackaged ? join(process.resourcesPath, 'bundle') : join(import.meta.dirname, '../build/bundle')
  versions = new Versions(home, builtin, data, process.env.VEILORA_TEST_KEY && !app.isPackaged ? process.env.VEILORA_TEST_KEY : PUBLIC_KEY)
  failedUpdate = versions.undone
  try { await start() } catch (e) { return giveUp(e.code) }
  const icon = nativeImage.createFromPath(join(import.meta.dirname, mac ? 'icons/trayTemplate.png' : 'icons/tray.png'))
  tray = new Tray(icon)
  tray.setToolTip('Veilora')
  menu()
  if (!mac) tray.on('click', openWindow)
  const hidden = process.argv.includes('--hidden') || (mac && app.getLoginItemSettings().wasOpenedAtLogin)
  if (hidden) { if (mac) app.dock?.hide() } else openWindow()
  const asked = join(home, 'asked-autostart')
  if (app.isPackaged && !hidden && !existsSync(asked) && !process.env.VEILORA_HOME) {
    writeFileSync(asked, '')
    const { response } = await dialog.showMessageBox(win, { type: 'question', message: L.autoAsk, detail: L.autoNote, buttons: [L.yes, L.no], defaultId: 0, cancelId: 1 })
    if (response === 0) setAutoStart(true)
  }
})
