import Foundation

/// What a device should be told, once, about the other devices on the account.
///
/// A message sent to a device that is gone is not copied anywhere else, and the server only keeps it for a while, so a
/// person arriving on a new device is the one person who cannot find that out by looking. They are told once, dismissibly,
/// and only while the account really does have another device.
///
/// This is the same rule as `web/src/lib/devices.ts` and `android/.../Devices.kt`, kept the same word for word.
enum OtherDevice {
    static let text = "Another device is signed in to this account. Messages sent to that device are not copied here, so if "
        + "you no longer have it, some of them may never reach you."

    /// The notice to show, or nil for none. `others` is how many devices the account has besides this one.
    static func notice(others: Int, alreadyTold: Bool) -> String? {
        others > 0 && !alreadyTold ? text : nil
    }

    /// The mark is kept per account, on the device: the same account on another phone is told there, once.
    private static func key(_ account: String) -> String { "devicesTold:\(account)" }

    static func told(account: String) -> Bool { UserDefaults.standard.bool(forKey: key(account)) }

    static func markTold(account: String) { UserDefaults.standard.set(true, forKey: key(account)) }
}

/// What a device is told when it cannot confirm its queue is sealed at rest.
///
/// The same rule and the same words as `web/src/lib/devices.ts`, `android/.../Devices.kt` and `kokogram-ui/src/devices.rs`.
/// A sealed queue says nothing at all: silence is the correct signal, and it is what keeps this line meaningful when it
/// appears. The words carry only what is true in the state that draws them and what clears it - a line shown by a build
/// that could not seal must not tell the person to open a newer one.
enum QueueSeal {
    static let text = "Kokogram could not seal the messages this device has not sent yet, so they are readable in its files. "
        + "Sending or discarding them and opening the app again clears this."

    static func notice(sealed: Bool, alreadyTold: Bool) -> String? {
        sealed || alreadyTold ? nil : text
    }

    private static func key(_ account: String) -> String { "queueTold:\(account)" }

    static func told(account: String) -> Bool { UserDefaults.standard.bool(forKey: key(account)) }

    static func markTold(account: String) { UserDefaults.standard.set(true, forKey: key(account)) }
}
