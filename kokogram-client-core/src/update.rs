//! Desktop self-update. Looks up the latest GitHub release, downloads the right file for this install,
//! checks it against the SHA256SUMS published with the release, and swaps it in on the next launch.
//!
//! Releases are not code-signed, so the hash only proves the download matches what the release lists.
//! Windows builds and AppImages update themselves. Anything else (deb, rpm, flatpak, Arch, macOS, a dev
//! build) is told about the new version with a link, because a package manager owns those files.
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/74mdi/kokogram/releases/latest";

/// What a newer release offers this install.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub version: String,
    /// The release page, always set.
    pub page: String,
    /// Set when this install can replace itself: the file to fetch and where it comes from.
    pub file: Option<File>,
    pub sums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub name: String,
    pub url: String,
}

/// The release this binary was built from (`KOKOGRAM_RELEASE`, set by the tag build). `None` for dev builds.
pub fn current() -> Option<&'static str> {
    option_env!("KOKOGRAM_RELEASE").map(|v| v.trim_start_matches('v')).filter(|v| !v.is_empty())
}

fn parts(v: &str) -> Option<Vec<u64>> {
    v.trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect()
}

/// True when `latest` is a higher dotted version than `cur`. Anything unparsable is never newer.
pub fn newer(cur: &str, latest: &str) -> bool {
    let (Some(mut a), Some(mut b)) = (parts(cur), parts(latest)) else { return false };
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    b > a
}

/// The release asset that replaces this install, as a suffix of its name, and the file it replaces. `None` when
/// something else owns the install.
///
/// A suffix rather than a whole name: the assets a release ships carry the version (`kokogram-0.12.10-x86_64.AppImage`),
/// and the first version of this looked for the unversioned name, which no release has ever contained - so the desktop
/// could not update itself and silently fell back to a link.
fn target() -> Option<(&'static str, PathBuf)> {
    #[cfg(windows)]
    {
        let suffix = if cfg!(target_vendor = "win7") { "-windows7.exe" } else { "-windows.exe" };
        return std::env::current_exe().ok().map(|p| (suffix, p));
    }
    #[cfg(target_os = "linux")]
    {
        let p = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())?;
        return Some(("-x86_64.AppImage", p));
    }
    #[allow(unreachable_code)]
    None
}

/// Whether the file we would replace sits in a folder we can write to (not Program Files, not a root-owned dir).
fn writable(file: &Path) -> bool {
    let Some(dir) = file.parent() else { return false };
    let probe = dir.join(".kokogram-update-probe");
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// Reads one `SHA256SUMS` line for `name`: `<hex>  <name>`.
pub fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (h, n) = l.split_once(char::is_whitespace)?;
        (n.trim().trim_start_matches('*') == name && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| h.to_ascii_lowercase())
    })
}

/// Picks what to offer from the release JSON. Pure, so it can be tested without the network.
pub fn offer(json: &serde_json::Value, cur: &str, target_name: Option<&str>) -> Option<Found> {
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if !newer(cur, &version) {
        return None;
    }
    let page = json["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or("https://github.com/74mdi/kokogram/releases/latest").to_string();
    let assets = json["assets"].as_array()?;
    let asset = |n: &str| assets.iter().find(|a| a["name"] == n).and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with("https://github.com/")).map(String::from);
    let sums_url = asset("SHA256SUMS");
    // The file that replaces this install is found by suffix, because its name carries the version.
    let file = target_name.and_then(|suffix| {
        assets
            .iter()
            .filter_map(|a| Some((a["name"].as_str()?, a["browser_download_url"].as_str()?)))
            .find(|(n, _)| n.starts_with("kokogram") && n.ends_with(suffix))
            .filter(|(_, u)| u.starts_with("https://github.com/"))
            .map(|(n, u)| File { name: n.to_string(), url: u.to_string() })
    });
    // Self-update needs the hash list. Without it, fall back to a link.
    let file = file.filter(|_| sums_url.is_some());
    Some(Found { version, page, file, sums_url })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).user_agent("kokogram-updater").build()
}

/// Asks GitHub for the latest release. `Ok(None)` means up to date, or a dev build that does not update.
pub fn check() -> Result<Option<Found>, String> {
    let Some(cur) = current() else { return Ok(None) };
    let json: serde_json::Value = agent().get(LATEST).set("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?.into_json().map_err(|e| e.to_string())?;
    let t = target().filter(|(_, p)| writable(p));
    Ok(offer(&json, cur, t.as_ref().map(|(n, _)| *n)))
}

fn staging(dir: &Path) -> PathBuf {
    dir.join("update")
}

/// Downloads the file, checks its hash against the release's SHA256SUMS, and leaves it staged for the next launch.
pub fn download(dir: &Path, f: &Found) -> Result<(), String> {
    let (Some(file), Some(sums_url)) = (&f.file, &f.sums_url) else { return Err("this install cannot update itself".into()) };
    let a = agent();
    let sums = a.get(sums_url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let want = sum_for(&sums, &file.name).ok_or("the release does not list a hash for this file")?;
    let st = staging(dir);
    let _ = std::fs::remove_dir_all(&st);
    std::fs::create_dir_all(&st).map_err(|e| e.to_string())?;
    let path = st.join(&file.name);
    let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut rd = a.get(&file.url).call().map_err(|e| e.to_string())?.into_reader();
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())?;
    let got = hex(&h.finalize());
    if got != want {
        let _ = std::fs::remove_dir_all(&st);
        return Err("the download does not match its published hash, so it was thrown away".into());
    }
    std::fs::write(st.join("ready"), format!("{}\n{}\n{}\n", f.version, file.name, got)).map_err(|e| e.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha_file(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return Some(hex(&h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

/// The version waiting to be installed on the next launch, if a verified download is staged.
pub fn staged(dir: &Path) -> Option<String> {
    let t = std::fs::read_to_string(staging(dir).join("ready")).ok()?;
    let v = t.lines().next()?.to_string();
    newer(current()?, &v).then_some(v)
}

/// Swaps `new` over `dest`. The old file is kept as `<dest>.old` until the next launch cleans it up, because Windows
/// refuses to overwrite a running exe but lets it be renamed.
fn swap(new: &Path, dest: &Path) -> std::io::Result<()> {
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".new");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(new, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    let mut old = dest.as_os_str().to_owned();
    old.push(".old");
    let old = PathBuf::from(old);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(dest, &old)?;
    if let Err(e) = std::fs::rename(&tmp, dest) {
        let _ = std::fs::rename(&old, dest);
        return Err(e);
    }
    Ok(())
}

/// Runs first thing at launch. If a verified download is staged, installs it and starts the new version.
/// Returns true when the new version was started and this process should exit.
pub fn apply_pending(dir: &Path) -> bool {
    if let Some((_, dest)) = target() {
        let mut old = dest.as_os_str().to_owned();
        old.push(".old");
        let _ = std::fs::remove_file(old);
    }
    let st = staging(dir);
    let Ok(ready) = std::fs::read_to_string(st.join("ready")) else { return false };
    let mut l = ready.lines();
    let (Some(version), Some(name), Some(sum)) = (l.next(), l.next(), l.next()) else { return false };
    let done = || {
        let _ = std::fs::remove_dir_all(&st);
    };
    let Some((tname, dest)) = target() else {
        done();
        return false;
    };
    let staged = st.join(name);
    if current().is_none_or(|c| !newer(c, version)) || name != tname || sha_file(&staged).as_deref() != Some(sum) {
        done();
        return false;
    }
    let ok = swap(&staged, &dest).is_ok();
    done();
    ok && relaunch(&dest)
}

fn relaunch(exe: &Path) -> bool {
    let mut c = std::process::Command::new(exe);
    c.args(std::env::args_os().skip(1));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0008);
    }
    #[cfg(target_os = "linux")]
    {
        for k in ["APPDIR", "ARGV0", "OWD"] {
            c.env_remove(k);
        }
    }
    c.spawn().is_ok()
}

/// Runs a blocking step on its own thread so the UI executor never waits on the network.
async fn off_thread<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await.map_err(|_| "the update thread stopped".to_string())?
}

pub async fn check_async() -> Result<Option<Found>, String> {
    off_thread(check).await
}

/// Downloads and stages the file, returning the staged version.
pub async fn download_async(dir: PathBuf, f: Found) -> Result<String, String> {
    off_thread(move || download(&dir, &f).map(|_| f.version.clone())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_compare_by_number_not_text() {
        assert!(newer("4.2.5", "4.3.0"));
        assert!(newer("4.2.5", "v4.2.10"));
        assert!(newer("4.2", "4.2.1"));
        assert!(!newer("4.2.5", "4.2.5"));
        assert!(!newer("4.10.0", "4.9.9"));
        assert!(!newer("4.2.5", "nightly"));
        assert!(!newer("4.2.5", "4.3.0-rc1"));
    }

    #[test]
    fn sums_lines_are_matched_by_exact_name() {
        let h = "a".repeat(64);
        let sums = format!("{h}  kokogram-x86_64.AppImage.zsync\n{}  kokogram-x86_64.AppImage\n", "B".repeat(64));
        assert_eq!(sum_for(&sums, "kokogram-x86_64.AppImage"), Some("b".repeat(64)));
        assert_eq!(sum_for(&sums, "missing"), None);
        assert_eq!(sum_for("short  kokogram-x86_64.AppImage", "kokogram-x86_64.AppImage"), None);
    }

    /// A release shaped like the real ones: every asset name carries the version.
    fn release(tag: &str) -> serde_json::Value {
        let v = tag.trim_start_matches('v');
        json!({"tag_name": tag, "html_url": "https://github.com/74mdi/kokogram/releases/tag/x", "assets": [
            {"name": format!("kokogram-{v}-x86_64.AppImage"), "browser_download_url": format!("https://github.com/74mdi/kokogram/releases/download/x/kokogram-{v}-x86_64.AppImage")},
            {"name": format!("kokogram-{v}-android-arm64.apk"), "browser_download_url": format!("https://github.com/74mdi/kokogram/releases/download/x/kokogram-{v}-android-arm64.apk")},
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/74mdi/kokogram/releases/download/x/SHA256SUMS"}]})
    }

    #[test]
    fn a_newer_release_offers_the_file_for_this_install() {
        // The defect this covers: the unversioned name below is what the first version looked for, and no release has
        // ever shipped it - so a desktop install could never update itself and fell back to a link without saying why.
        let f = offer(&release("v4.3.0"), "4.2.5", Some("-x86_64.AppImage")).unwrap();
        assert_eq!(f.version, "4.3.0");
        assert_eq!(f.file.as_ref().unwrap().name, "kokogram-4.3.0-x86_64.AppImage", "the file offered is the one the release actually ships");
        assert!(f.sums_url.is_some());
        assert!(
            !release("v4.3.0")["assets"].as_array().unwrap().iter().any(|a| a["name"] == "kokogram-x86_64.AppImage"),
            "and the name it used to look for is in no release",
        );
    }

    #[test]
    fn installs_owned_by_a_package_manager_get_only_the_link() {
        let f = offer(&release("v4.3.0"), "4.2.5", None).unwrap();
        assert_eq!(f.file, None);
        assert_eq!(f.page, "https://github.com/74mdi/kokogram/releases/tag/x");
    }

    #[test]
    fn no_hash_list_means_no_self_update() {
        let mut r = release("v4.3.0");
        r["assets"].as_array_mut().unwrap().pop();
        assert_eq!(offer(&r, "4.2.5", Some("kokogram-client-windows.exe")).unwrap().file, None);
    }

    #[test]
    fn same_version_and_foreign_hosts_are_ignored() {
        assert_eq!(offer(&release("v4.2.5"), "4.2.5", None), None);
        let mut r = release("v4.3.0");
        r["html_url"] = json!("https://evil.example/x");
        r["assets"][0]["browser_download_url"] = json!("https://evil.example/kokogram.exe");
        let f = offer(&r, "4.2.5", Some("kokogram-client-windows.exe")).unwrap();
        assert_eq!(f.page, "https://github.com/74mdi/kokogram/releases/latest");
        assert_eq!(f.file, None);
    }

    #[test]
    fn swap_keeps_the_old_file_and_installs_the_new_one() {
        let d = std::env::temp_dir().join(format!("kokogram-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (dest, new) = (d.join("kokogram"), d.join("download"));
        std::fs::write(&dest, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        swap(&new, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(d.join("kokogram.old")).unwrap(), "old");
        assert!(!d.join("kokogram.new").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_failed_swap_puts_the_old_file_back() {
        let d = std::env::temp_dir().join(format!("kokogram-swapfail-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let dest = d.join("kokogram");
        std::fs::write(&dest, "old").unwrap();
        assert!(swap(&d.join("missing"), &dest).is_err());
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "old");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Serves each path once from a loopback socket, so `download` runs against real HTTP.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for _ in 0..files.len() {
                let (mut c, _) = l.accept().unwrap();
                let mut req = [0u8; 2048];
                let n = c.read(&mut req).unwrap();
                let line = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let body = files.iter().find(|(p, _)| line.contains(p)).map(|(_, b)| b.clone()).unwrap_or_default();
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = c.write_all(&body);
            }
        });
        base
    }

    fn found(base: &str) -> Found {
        Found { version: "9.9.9".into(), page: String::new(), file: Some(File { name: "kokogram-x86_64.AppImage".into(), url: format!("{base}/file") }), sums_url: Some(format!("{base}/sums")) }
    }

    #[test]
    fn a_download_that_matches_its_hash_is_staged() {
        let body = b"pretend binary".to_vec();
        let sums = format!("{}  kokogram-x86_64.AppImage\n", hex(&Sha256::digest(&body)));
        let base = serve(vec![("/sums", sums.into_bytes()), ("/file", body.clone())]);
        let d = std::env::temp_dir().join(format!("kokogram-dl-ok-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        download(&d, &found(&base)).unwrap();
        assert_eq!(std::fs::read(d.join("update/kokogram-x86_64.AppImage")).unwrap(), body);
        assert!(std::fs::read_to_string(d.join("update/ready")).unwrap().starts_with("9.9.9\nkokogram-x86_64.AppImage\n"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_download_that_does_not_match_is_thrown_away() {
        let sums = format!("{}  kokogram-x86_64.AppImage\n", "0".repeat(64));
        let base = serve(vec![("/sums", sums.into_bytes()), ("/file", b"tampered".to_vec())]);
        let d = std::env::temp_dir().join(format!("kokogram-dl-bad-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(download(&d, &found(&base)).unwrap_err().contains("does not match"));
        assert!(!d.join("update").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
