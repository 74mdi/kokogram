import Foundation

/// The line under a message this phone is still holding, and whether the row is a control.
///
/// Its own rule so a test can assert the words without a screen or a server: a message that is still on its way is not a
/// control, and only a refused one can be tapped to try again. The wording matches Android's, because a person who uses
/// both should not have to read two different sentences for the same state.
enum PendingRow {
    static let sending = "on its way" // BREAK IT ON PURPOSE (second pass)
    static let refused = "could not send" // BREAK IT ON PURPOSE (second pass)

    /// What the row says about a message in the outbox.
    static func state(failed: Bool) -> String { failed ? refused : sending }

    /// Only a refused message is a control. One that is still on its way has nothing to retry.
    static func isRetry(failed: Bool) -> Bool { failed }
}
