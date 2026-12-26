//! Everything about update packages that has to be trusted: checking, unpacking, switching and going back.
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ed25519_dalek::pkcs8::DecodePublicKey;
use ed25519_dalek::{Signature, VerifyingKey};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use veilora_server::updates::{TARGET, newer};

/// Raised when the program window changes in a way that an updated server depends on.
pub const SHELL: u64 = 2;
/// Installed copies accept only updates signed with the matching private key.
pub const PUBLIC_KEY: &str = include_str!("../update-key.pub");
/// The server as it comes with the installer, next to the program itself.
pub const SERVER: &str = if cfg!(windows) { "veilora-server.exe" } else { "veilora-server" };
/// The name it runs under, which is what a firewall shows when it asks.
const EXE: &str = if cfg!(windows) { "Veilora.exe" } else { "Veilora" };
const LIMIT: u64 = 400_000_000;

#[derive(Debug)]
pub struct Refused {
    pub code: &'static str,
    pub cause: String,
}
impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Self {
        Refused { code: "update_failed", cause: e.to_string() }
    }
}
fn refuse(code: &'static str) -> Refused {
    Refused { code, cause: String::new() }
}

/// Windows keeps files locked for a moment after a program ends, and virus scanners do the same with new ones.
fn patiently<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        match f() {
            // 32 and 33 are Windows' "used by another program".
            Err(e) if (matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::ResourceBusy | ErrorKind::DirectoryNotEmpty) || cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))) && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(200));
            }
            r => return r,
        }
    }
}
fn remove(path: &Path) -> io::Result<()> {
    patiently(|| {
        let done = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        done.or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e) })
    })
}
/// Clean-up is a courtesy: a locked file must not turn a good update, or a good rollback, into a failure.
fn tidy(path: &Path) {
    let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}
/// Puts a program in place. Never written over the old one: macOS stops programs whose file changed under them.
fn put_program(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = patiently(|| fs::File::create(&tmp))?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    #[cfg(unix)]
    fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    patiently(|| fs::rename(&tmp, path))
}

/// A package is a 64-byte Ed25519 signature, one line of JSON saying what it is, and the gzipped server.
/// Nothing is parsed before the signature holds.
fn open(package: &[u8], key: &str) -> Result<(String, Vec<u8>), Refused> {
    let bad = || refuse("update_untrusted");
    let (signature, body) = package.split_first_chunk::<64>().ok_or_else(bad)?;
    let key = VerifyingKey::from_public_key_pem(key.trim()).map_err(|_| bad())?;
    key.verify_strict(body, &Signature::from_bytes(signature)).map_err(|_| bad())?;
    let end = body.iter().position(|b| *b == b'\n').ok_or_else(bad)?;
    let about: Value = serde_json::from_slice(&body[..end]).map_err(|_| bad())?;
    let version = about["version"].as_str().filter(|v| newer(v, "0.0.0")).ok_or_else(bad)?;
    if about["target"] != TARGET {
        return Err(bad());
    }
    if about["shell"].as_u64().is_none_or(|s| s > SHELL) {
        return Err(refuse("update_needs_installer"));
    }
    let mut exe = vec![];
    GzDecoder::new(&body[end + 1..]).take(LIMIT).read_to_end(&mut exe)?;
    if exe.is_empty() || exe.len() as u64 == LIMIT {
        return Err(bad());
    }
    Ok((version.into(), exe))
}

pub struct Versions {
    home: PathBuf,
    /// The server that came with the installer, and its version.
    builtin: (PathBuf, String),
    key: String,
    /// The version whose trial never finished last time, or nothing.
    pub undone: String,
}

const FILES: [&str; 3] = ["veilora.db", "veilora.db-wal", "veilora.db-shm"];

impl Versions {
    pub fn new(home: &Path, builtin: PathBuf, version: &str, key: &str) -> io::Result<Self> {
        let mut v = Versions { home: home.into(), builtin: (builtin, version.into()), key: key.into(), undone: String::new() };
        fs::create_dir_all(v.dir())?;
        // A trial left over from last time never reported success (say, a power cut), so it is undone.
        v.undone = v.read("trial");
        v.rollback()?;
        Ok(v)
    }
    pub fn dir(&self) -> PathBuf {
        self.home.join("versions")
    }
    pub fn data(&self) -> PathBuf {
        self.home.join("data")
    }
    fn saved(&self) -> PathBuf {
        self.home.join("rollback")
    }
    fn read(&self, key: &str) -> String {
        let s: Value = fs::read(self.home.join("update.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s[key].as_str().unwrap_or("").to_string()
    }
    fn write(&self, state: Value) -> io::Result<()> {
        let tmp = self.home.join("update.json.tmp");
        fs::write(&tmp, state.to_string())?;
        patiently(|| fs::rename(&tmp, self.home.join("update.json")))
    }

    /// The version to run now and its program.
    pub fn current(&self) -> (String, PathBuf) {
        let v = self.read("current");
        let exe = self.dir().join(&v).join(EXE);
        // A newer installer wins over an older download.
        if newer(&v, &self.builtin.1) && exe.is_file() { (v, exe) } else { (self.builtin.1.clone(), self.builtin.0.clone()) }
    }

    /// Call with the server stopped. The server always runs from the same place, so that a firewall
    /// that was told to let it through keeps doing so after an update.
    pub fn prepare(&self) -> io::Result<(String, PathBuf)> {
        let (version, from) = self.current();
        let to = self.home.join("server").join(EXE);
        let bytes = patiently(|| fs::read(&from))?;
        if fs::read(&to).ok().as_ref() != Some(&bytes) {
            put_program(&to, &bytes)?;
        }
        Ok((version, to))
    }

    pub fn unpack(&self, file: &Path) -> Result<String, Refused> {
        let (version, exe) = open(&patiently(|| fs::read(file))?, &self.key)?;
        if !newer(&version, &self.current().0) {
            return Err(refuse("update_not_newer"));
        }
        put_program(&self.dir().join(&version).join(EXE), &exe)?;
        tidy(file);
        Ok(version)
    }

    /// Call with the server stopped: keeps the data as it is now, then points to the new version.
    pub fn begin(&self, version: &str) -> io::Result<()> {
        let (data, saved) = (self.data(), self.saved());
        remove(&saved)?;
        fs::create_dir_all(&saved)?;
        for f in &FILES[..2] {
            if data.join(f).exists() {
                patiently(|| fs::copy(data.join(f), saved.join(f)))?;
            }
        }
        self.write(json!({ "current": version, "previous": self.current().0, "trial": version }))
    }

    /// Call with the server stopped.
    pub fn rollback(&self) -> io::Result<()> {
        let (trial, data, saved) = (self.read("trial"), self.data(), self.saved());
        if trial.is_empty() {
            return Ok(());
        }
        if saved.join(FILES[0]).exists() {
            for f in FILES {
                remove(&data.join(f))?;
            }
            for f in &FILES[..2] {
                if saved.join(f).exists() {
                    patiently(|| fs::copy(saved.join(f), data.join(f)))?;
                }
            }
        }
        self.write(json!({ "current": self.read("previous") }))?;
        tidy(&self.dir().join(trial));
        Ok(())
    }

    pub fn confirm(&self) -> io::Result<()> {
        if self.read("trial").is_empty() {
            return Ok(());
        }
        let (current, previous) = (self.read("current"), self.read("previous"));
        self.write(json!({ "current": current, "previous": previous }))?;
        tidy(&self.saved());
        for f in fs::read_dir(self.dir())?.flatten().filter(|f| f.file_name() != *current && f.file_name() != *previous) {
            tidy(&f.path());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::pkcs8::EncodePublicKey;
    use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
    use ed25519_dalek::{Signer, SigningKey};

    struct Shop {
        home: PathBuf,
        key: SigningKey,
        v: Versions,
    }
    impl Drop for Shop {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.home);
        }
    }
    fn shop(name: &str) -> Shop {
        let home = std::env::temp_dir().join(format!("veilora-update-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("data")).unwrap();
        fs::write(home.join("builtin"), "builtin 1.0.0").unwrap();
        fs::write(home.join("data/veilora.db"), "old data").unwrap();
        let key = SigningKey::from_bytes(&[7; 32]);
        let v = open_at(&home, &key, "1.0.0");
        Shop { home, key, v }
    }
    fn open_at(home: &Path, key: &SigningKey, builtin: &str) -> Versions {
        Versions::new(home, home.join("builtin"), builtin, &key.verifying_key().to_public_key_pem(LineEnding::LF).unwrap()).unwrap()
    }
    impl Shop {
        fn sign(&self, key: &SigningKey, about: Value) -> PathBuf {
            let mut body = format!("{about}\n").into_bytes();
            let mut gz = flate2::write::GzEncoder::new(&mut body, flate2::Compression::fast());
            gz.write_all(format!("program {}", about["version"]).as_bytes()).unwrap();
            gz.finish().unwrap();
            let file = self.home.join("p.update");
            fs::write(&file, [&key.sign(&body).to_bytes()[..], &body].concat()).unwrap();
            file
        }
        fn pack(&self, version: &str) -> PathBuf {
            self.sign(&self.key, json!({ "version": version, "shell": SHELL, "target": TARGET }))
        }
        fn update(&self, version: &str) {
            self.v.begin(&self.v.unpack(&self.pack(version)).unwrap()).unwrap();
        }
        fn db(&self) -> String {
            fs::read_to_string(self.home.join("data/veilora.db")).unwrap()
        }
    }

    #[test]
    fn the_real_key_is_readable() {
        VerifyingKey::from_public_key_pem(PUBLIC_KEY.trim()).unwrap();
    }

    #[test]
    fn only_packages_signed_with_our_key_are_unpacked() {
        let s = shop("trust");
        let refused = |file: PathBuf, code: &str| assert_eq!(s.v.unpack(&file).unwrap_err().code, code);
        let about = |version: &str, shell: u64, target: &str| json!({ "version": version, "shell": shell, "target": target });
        refused(s.sign(&SigningKey::from_bytes(&[8; 32]), about("1.1.0", SHELL, TARGET)), "update_untrusted");
        refused(s.sign(&s.key, about("1.1.0", SHELL, "other")), "update_untrusted");
        refused(s.sign(&s.key, about("../../x", SHELL, TARGET)), "update_untrusted");
        refused(s.sign(&s.key, about("1.1.0", SHELL + 1, TARGET)), "update_needs_installer");
        refused(s.pack("1.0.0"), "update_not_newer");
        refused(s.pack("0.9.0"), "update_not_newer");
        let damaged = s.pack("1.1.0");
        let mut bytes = fs::read(&damaged).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&damaged, &bytes).unwrap();
        refused(damaged.clone(), "update_untrusted");
        fs::write(&damaged, "short").unwrap();
        refused(damaged, "update_untrusted");
        assert_eq!(s.v.current().0, "1.0.0");
    }

    #[test]
    fn a_good_update_stays_and_a_newer_installer_replaces_it() {
        let s = shop("good");
        let runs = || fs::read_to_string(s.v.prepare().unwrap().1).unwrap();
        assert_eq!(runs(), "builtin 1.0.0");
        s.update("1.1.0");
        // The version on trial is the one that has to be started.
        assert_eq!(runs(), "program \"1.1.0\"");
        s.v.confirm().unwrap();
        assert_eq!(open_at(&s.home, &s.key, "1.0.0").current().0, "1.1.0");
        for v in ["1.2.0", "1.3.0"] {
            s.update(v);
            s.v.confirm().unwrap();
        }
        assert!(!s.home.join("versions/1.1.0").exists() && s.home.join("versions/1.2.0").exists());
        assert_eq!(open_at(&s.home, &s.key, "2.0.0").current().1, s.home.join("builtin"));
    }

    #[test]
    fn a_failed_update_brings_back_the_old_version_and_data() {
        let s = shop("failed");
        s.update("1.1.0");
        s.v.confirm().unwrap();
        s.update("1.2.0");
        for f in FILES {
            fs::write(s.home.join("data").join(f), "changed by 1.2.0").unwrap();
        }
        s.v.rollback().unwrap();
        assert_eq!((s.v.current().0.as_str(), s.db().as_str()), ("1.1.0", "old data"));
        assert!(!s.home.join("data/veilora.db-wal").exists());
    }

    #[test]
    fn losing_power_in_the_middle_counts_as_a_failure() {
        let s = shop("power");
        s.update("1.1.0");
        fs::write(s.home.join("data/veilora.db"), "half done").unwrap();
        let again = open_at(&s.home, &s.key, "1.0.0");
        assert_eq!((again.undone.as_str(), again.current().0.as_str(), s.db().as_str()), ("1.1.0", "1.0.0", "old data"));
        assert_eq!(open_at(&s.home, &s.key, "1.0.0").undone, "");
    }

    #[test]
    fn only_locked_files_are_tried_again() {
        let mut n = 0;
        let mut attempt = |kind: ErrorKind, good: i32| patiently(|| { n += 1; if n < good { Err(kind.into()) } else { Ok(n) } }).map_err(|e| e.kind());
        assert_eq!(attempt(ErrorKind::PermissionDenied, 3), Ok(3));
        assert_eq!(attempt(ErrorKind::StorageFull, 9), Err(ErrorKind::StorageFull));
        assert_eq!(n, 4);
    }
}
