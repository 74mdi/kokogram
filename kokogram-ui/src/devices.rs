//! What a device is told, once, about the other devices on the account.
//!
//! The same rule and the same words as `web/src/lib/devices.ts`, `android/.../Devices.kt` and `ios/.../OtherDevice.swift`.
//! A message sent to a device that is gone is not copied anywhere else and the server only keeps it for a while, so a
//! person arriving on a new device is the one person who cannot find that out by looking.

pub const OTHER_DEVICE_NOTICE: &str = "Another device is signed in to this account. Messages sent to that device are not \
copied here, so if you no longer have it, some of them may never reach you.";

/// The notice to show, or `None` for none. `others` is how many devices the account has besides this one.
pub fn other_device_notice(others: usize, already_told: bool) -> Option<&'static str> {
    if others > 0 && !already_told {
        Some(OTHER_DEVICE_NOTICE)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_device_on_an_account_with_another_one_is_told_once() {
        assert_eq!(other_device_notice(1, false), Some(OTHER_DEVICE_NOTICE));
        assert_eq!(other_device_notice(3, false), Some(OTHER_DEVICE_NOTICE));
        assert_eq!(other_device_notice(1, true), None, "told once is told once");
    }

    #[test]
    fn a_device_that_is_alone_is_told_nothing() {
        assert_eq!(other_device_notice(0, false), None);
        assert_eq!(other_device_notice(0, true), None);
    }

    #[test]
    fn the_notice_says_what_actually_happens_to_the_messages() {
        assert!(OTHER_DEVICE_NOTICE.contains("not copied here"));
        assert!(!OTHER_DEVICE_NOTICE.contains("lost"));
    }
}
