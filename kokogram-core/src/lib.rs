//! Shared validation rules. Used by server and clients so both sides agree.

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;
pub const MESSAGE_MAX_BYTES: usize = 4000;

#[derive(Debug, PartialEq, Eq)]
pub enum UsernameError {
    TooShort,
    TooLong,
    BadChar(char),
}

/// Lowercases and validates. Identity is the username only; uniqueness is case-insensitive.
pub fn normalize_username(raw: &str) -> Result<String, UsernameError> {
    let n = raw.chars().count();
    if n < USERNAME_MIN {
        return Err(UsernameError::TooShort);
    }
    if n > USERNAME_MAX {
        return Err(UsernameError::TooLong);
    }
    let lower = raw.to_lowercase();
    if let Some(c) = lower
        .chars()
        .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-')))
    {
        return Err(UsernameError::BadChar(c));
    }
    Ok(lower)
}

pub fn password_ok(p: &str) -> bool {
    (PASSWORD_MIN..=PASSWORD_MAX).contains(&p.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_bounds() {
        assert_eq!(normalize_username("ab"), Err(UsernameError::TooShort));
        assert!(normalize_username("abc").is_ok());
        assert!(normalize_username(&"a".repeat(32)).is_ok());
        assert_eq!(normalize_username(&"a".repeat(33)), Err(UsernameError::TooLong));
    }

    #[test]
    fn charset_and_case() {
        assert_eq!(normalize_username("Bob_1.x-y").unwrap(), "bob_1.x-y");
        assert_eq!(normalize_username("bob smith"), Err(UsernameError::BadChar(' ')));
        assert_eq!(normalize_username("bøb"), Err(UsernameError::BadChar('ø')));
        assert_eq!(normalize_username("bob@x"), Err(UsernameError::BadChar('@')));
    }

    #[test]
    fn password_len() {
        assert!(!password_ok("short"));
        assert!(password_ok("longenough"));
        assert!(!password_ok(&"x".repeat(129)));
    }
}

/// Reads `KOKOGRAM_*`, falling back to the pre-rename `CORD_*` name so existing deployments keep working.
pub fn env_var(name: &str) -> Result<String, std::env::VarError> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => match name.strip_prefix("KOKOGRAM_") {
            Some(rest) => std::env::var(format!("CORD_{rest}")),
            None => Err(std::env::VarError::NotPresent),
        },
        r => r,
    }
}

/// Like [`env_var`] for presence checks.
pub fn env_var_os(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).or_else(|| name.strip_prefix("KOKOGRAM_").and_then(|rest| std::env::var_os(format!("CORD_{rest}"))))
}

/// One-time migration after the Cord to Kokogram rename: if `new` does not exist but `old` does, rename it
/// (and its SQLite `-wal` and `-shm` siblings, or a whole directory). Returns true when something moved.
/// Never overwrites: if `new` exists, nothing happens.
pub fn migrate_legacy_path(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<bool> {
    if new.exists() || !old.exists() {
        return Ok(false);
    }
    std::fs::rename(old, new)?;
    for suffix in ["-wal", "-shm"] {
        let (o, n) = (format!("{}{suffix}", old.display()), format!("{}{suffix}", new.display()));
        if std::path::Path::new(&o).exists() {
            std::fs::rename(o, n)?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod migrate_tests {
    use super::*;

    #[test]
    fn moves_old_to_new_once_and_never_overwrites() {
        let d = std::env::temp_dir().join(format!("kokogram-mig-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (old, new) = (d.join("cord.db"), d.join("kokogram.db"));
        std::fs::write(&old, "a").unwrap();
        std::fs::write(d.join("cord.db-wal"), "w").unwrap();
        assert!(migrate_legacy_path(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(d.join("kokogram.db-wal")).unwrap(), "w");
        assert!(!old.exists());
        std::fs::write(&old, "b").unwrap();
        assert!(!migrate_legacy_path(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "a");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn env_falls_back_to_cord_name() {
        std::env::set_var("CORD_KOKOGRAM_TEST_X", "1");
        assert_eq!(env_var("KOKOGRAM_KOKOGRAM_TEST_X").unwrap(), "1");
        std::env::set_var("KOKOGRAM_KOKOGRAM_TEST_X", "2");
        assert_eq!(env_var("KOKOGRAM_KOKOGRAM_TEST_X").unwrap(), "2");
    }
}
