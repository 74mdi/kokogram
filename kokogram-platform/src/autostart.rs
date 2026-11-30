//! Start Kokogram when the user signs in to the computer.
//!
//! Linux: an XDG autostart entry. macOS: a LaunchAgent. Windows: the per-user Run registry key, set
//! with the `reg` tool that ships with the system. Nothing needs admin rights and nothing is
//! installed system-wide.

use std::io;
use std::path::{Path, PathBuf};

const ID: &str = "chat.kokogram.client";

/// The text of the Linux autostart entry.
pub fn desktop_entry(exe: &Path) -> String {
    format!("[Desktop Entry]\nType=Application\nName=Kokogram\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n", exe.display())
}

/// The text of the macOS LaunchAgent.
pub fn launch_agent(exe: &Path) -> String {
    let p = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>{ID}</string>\n  <key>ProgramArguments</key><array><string>{p}</string></array>\n  <key>RunAtLoad</key><true/>\n</dict>\n</plist>\n"
    )
}

fn file_for(os: &str, config: &Path, home: &Path) -> Option<PathBuf> {
    match os {
        "linux" => Some(config.join("autostart").join("kokogram.desktop")),
        "macos" => Some(home.join("Library").join("LaunchAgents").join(format!("{ID}.plist"))),
        _ => None,
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn is_enabled() -> bool {
    match std::env::consts::OS {
        "windows" => std::process::Command::new("reg").args(["query", RUN_KEY, "/v", "Kokogram"]).output().map(|o| o.status.success()).unwrap_or(false),
        os => file_for(os, &crate::paths::config_dir(), &home()).map(|f| f.exists()).unwrap_or(false),
    }
}

pub fn set_enabled(on: bool) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    set_for(std::env::consts::OS, on, &exe, &crate::paths::config_dir(), &home())
}

fn set_for(os: &str, on: bool, exe: &Path, config: &Path, home: &Path) -> io::Result<()> {
    if os == "windows" {
        let mut c = std::process::Command::new("reg");
        if on {
            c.args(["add", RUN_KEY, "/v", "Kokogram", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]);
        } else {
            c.args(["delete", RUN_KEY, "/v", "Kokogram", "/f"]);
        }
        let out = c.output()?;
        // Deleting a value that is not there is fine: the goal state already holds.
        return if out.status.success() || !on { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string())) };
    }
    let file = file_for(os, config, home).ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "no autostart on this system"))?;
    if on {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&file, if os == "macos" { launch_agent(exe) } else { desktop_entry(exe) })
    } else {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kokogram-platform-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn linux_entry_is_written_and_removed() {
        let d = scratch("linux");
        let exe = Path::new("/opt/kokogram/kokogram-client");
        set_for("linux", true, exe, &d.join("cfg"), &d).unwrap();
        let text = std::fs::read_to_string(d.join("cfg/autostart/kokogram.desktop")).unwrap();
        assert!(text.contains("Exec=\"/opt/kokogram/kokogram-client\""));
        set_for("linux", false, exe, &d.join("cfg"), &d).unwrap();
        assert!(!d.join("cfg/autostart/kokogram.desktop").exists());
        set_for("linux", false, exe, &d.join("cfg"), &d).unwrap();
    }

    #[test]
    fn macos_agent_is_valid_and_escaped() {
        let d = scratch("mac");
        set_for("macos", true, Path::new("/Applications/Kokogram & Co/kokogram"), &d, &d).unwrap();
        let text = std::fs::read_to_string(d.join("Library/LaunchAgents/chat.kokogram.client.plist")).unwrap();
        assert!(text.contains("<string>/Applications/Kokogram &amp; Co/kokogram</string>"));
        assert!(text.contains("<key>RunAtLoad</key><true/>"));
    }
}
