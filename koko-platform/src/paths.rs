use std::path::{Path, PathBuf};

/// Where the user's config directory is, from the environment values for each OS. Split out so the
/// rules can be tested for all three systems on any machine.
pub fn config_base(os: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let home = || env("HOME").or_else(|| env("USERPROFILE")).map(PathBuf::from);
    match os {
        "windows" => env("APPDATA").map(PathBuf::from).or_else(|| home().map(|h| h.join("AppData").join("Roaming"))),
        "macos" => home().map(|h| h.join("Library").join("Application Support")),
        _ => env("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".config"))),
    }
}

/// The config directory on this machine, or the current directory if nothing is set.
pub fn config_dir() -> PathBuf {
    config_base(std::env::consts::OS, &|k| std::env::var(k).ok()).unwrap_or_else(|| Path::new(".").to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn linux_prefers_xdg_then_home() {
        assert_eq!(config_base("linux", &env(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")])), Some("/x".into()));
        assert_eq!(config_base("linux", &env(&[("HOME", "/h")])), Some("/h/.config".into()));
        assert_eq!(config_base("linux", &env(&[])), None);
    }

    #[test]
    fn macos_uses_application_support() {
        assert_eq!(config_base("macos", &env(&[("HOME", "/Users/a")])), Some("/Users/a/Library/Application Support".into()));
    }

    #[test]
    fn windows_uses_appdata_then_profile() {
        assert_eq!(config_base("windows", &env(&[("APPDATA", "C:\\A")])), Some("C:\\A".into()));
        assert_eq!(config_base("windows", &env(&[("USERPROFILE", "C:\\U")])), Some(PathBuf::from("C:\\U").join("AppData").join("Roaming")));
    }
}
