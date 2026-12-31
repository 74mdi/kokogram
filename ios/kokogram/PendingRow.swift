import Foundation

/// The line under a message this phone is still holding, and whether the row is a control.
///
/// Its own rule so a test can assert the words without a screen or a server: a message that is still on its way is not a
/// control, and only a refused one can be tapped to try again. The wording matches Android's, because a person who uses
/// both should not have to read two different sentences for the same state.
enum PendingRow {
    static let sending = "sending"
    static let refused = "not sent, tap to try again"
    static let waiting = "waiting"
    /// The link is not there, so nothing is on its way. The same sentence as the web and Android rows.
    static let waitingForLink = "waiting for the connection"

    /// What the row says about a message in the outbox. `waiting` carries the reason when the message is waiting for
    /// something that is not the network - someone who has not opened Kokogram on a device yet - and is nil otherwise.
    /// Waiting is not sending: nothing is on its way, and the sentence says who it is waiting for.
    static func state(failed: Bool, waiting reason: String?, online: Bool = true) -> String {
        if failed { return refused }
        // A reason is a fact about the message, and it outranks the link: the message cannot go even once the link is
        // back, so telling the person to wait for the connection would be true and useless.
        if let reason = reason { return "\(waiting) · \(reason)" }
        if !online { return waitingForLink }
        return sending
    }

    /// Only a refused message is a control. One that is still on its way has nothing to retry, and one that is waiting
    /// cannot go until its reason stops being true, so tapping it would do nothing.
    static func isRetry(failed: Bool, waiting reason: String?) -> Bool { failed && reason == nil }

    /// A message that can neither go nor be retried has to be removable, or it sits in the chat for ever as something
    /// the person can neither finish nor take back. A refused one can be discarded for the same reason.
    static func canDiscard(failed: Bool, waiting reason: String?) -> Bool { failed || reason != nil }
}
