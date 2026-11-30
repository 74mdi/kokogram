//! Desktop notifications through the tool each system already has: `notify-send` on Linux,
//! `osascript` on macOS and a PowerShell balloon on Windows. Failures are silent on purpose: a missing
//! notifier must never get in the way of chat.

use std::process::{Command, Stdio};

/// What to show. With `hide` the real text and sender are replaced by "New message".
pub fn text(sender: &str, body: &str, hide: bool) -> (String, String) {
    if hide {
        ("New message".into(), String::new())
    } else {
        (sender.chars().take(80).collect(), body.chars().take(200).collect())
    }
}

/// AppleScript string literal: backslash and quote escaped.
pub fn applescript_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// PowerShell single-quoted literal: a quote is doubled.
pub fn powershell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn show(title: &str, body: &str) {
    let mut cmd = match std::env::consts::OS {
        "macos" => {
            let mut c = Command::new("osascript");
            c.args(["-e", &format!("display notification {} with title {}", applescript_quote(body), applescript_quote(title))]);
            c
        }
        "windows" => {
            let script = format!(
                "Add-Type -AssemblyName System.Windows.Forms; $n = New-Object System.Windows.Forms.NotifyIcon; $n.Icon = [System.Drawing.SystemIcons]::Information; $n.Visible = $true; $n.ShowBalloonTip(5000, {}, {}, 'None'); Start-Sleep -Seconds 6; $n.Dispose()",
                powershell_quote(title),
                powershell_quote(if body.is_empty() { " " } else { body })
            );
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
            c
        }
        _ => {
            let mut c = Command::new("notify-send");
            c.args(["--app-name=Kokogram", "--", title, body]);
            c
        }
    };
    let _ = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_notifications_show_nothing_private() {
        assert_eq!(text("alice", "secret", true), ("New message".to_string(), String::new()));
        assert_eq!(text("alice", "hi", false), ("alice".to_string(), "hi".to_string()));
    }

    #[test]
    fn long_text_is_cut() {
        assert_eq!(text("a", &"x".repeat(500), false).1.len(), 200);
    }

    #[test]
    fn quoting_keeps_scripts_closed() {
        assert_eq!(applescript_quote(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(powershell_quote("it's"), "'it''s'");
    }
}
