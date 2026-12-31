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
    fn an_unsealed_queue_is_told_once_and_a_sealed_one_is_not_told_at_all() {
        assert_eq!(queue_notice(false, false), Some(QUEUE_UNSEALED_NOTICE));
        assert_eq!(queue_notice(false, true), None, "told once is told once");
        assert_eq!(queue_notice(true, false), None, "a sealed queue says nothing: silence is the signal");
    }

    #[test]
    fn the_queue_notice_says_what_is_wrong_and_what_to_do() {
        assert!(QUEUE_UNSEALED_NOTICE.contains("readable in its files"), "it has to say what the risk is");
        assert!(QUEUE_UNSEALED_NOTICE.contains("Sending or discarding them"), "and what clears it");
        // The line is drawn by a build that could not seal, so it must not tell the person to update: they are on the
        // build that is on screen, and "open the newest version" is advice they have already taken or cannot take.
        assert!(!QUEUE_UNSEALED_NOTICE.contains("newest version"), "it must not tell someone on this build to update to it");
    }

    #[test]
    fn the_notice_says_what_actually_happens_to_the_messages() {
        assert!(OTHER_DEVICE_NOTICE.contains("not copied here"));
        assert!(!OTHER_DEVICE_NOTICE.contains("lost"));
    }
}

/// What a device is told when it cannot confirm its queue is sealed at rest.
///
/// This is the state the release note cannot reach: a person whose queue did not get sealed is holding message text in a
/// file anything on the machine can read, and nothing on the screen says so. The words are the same on every client, and
/// they say what is true, what it costs and what to do - in that order, because a warning with no action is noise.
pub const QUEUE_UNSEALED_NOTICE: &str = "Kokogram could not seal the messages this device has not sent yet, so they are \
readable in its files. Sending or discarding them and opening the app again clears this.";

/// The notice to show, or `None`. `sealed` is the core's answer about this device's queue, and a queue that is sealed
/// says nothing at all: silence is the correct signal there, and it is what keeps this line meaningful when it appears.
pub fn queue_notice(sealed: bool, already_told: bool) -> Option<&'static str> {
    if sealed || already_told {
        None
    } else {
        Some(QUEUE_UNSEALED_NOTICE)
    }
}
