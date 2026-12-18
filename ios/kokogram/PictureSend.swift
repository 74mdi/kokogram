import Foundation

/// The rules for sending a picture that do not need a photo library: when the button is offered, which picker this
/// iOS version has, and what caption goes with the picture. Kept free of UIKit so the tests can drive them.
enum PictureSend {
    /// The composer offers a picture button only with a chat open and nobody blocked: a blocked person cannot reach
    /// you, so a picture to them would go nowhere.
    static func canOffer(hasChat: Bool, blocked: Bool) -> Bool {
        hasChat && !blocked
    }

    /// iOS 14 has the photo picker, which hands back only what the person chose and needs no library access.
    /// Below that, the older picker is the only one there is.
    static func usesPhotoPicker(majorVersion: Int) -> Bool {
        majorVersion >= 14
    }

    /// What travels with the picture: the words typed in the composer, trimmed, or nothing at all.
    static func caption(_ typed: String) -> String {
        typed.trimmingCharacters(in: .whitespacesAndNewlines)
    }
}
