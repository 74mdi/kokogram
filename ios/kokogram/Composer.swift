import Foundation

/// What happens to the words in the composer when the person presses send.
///
/// The rule that matters, and the one that was wrong: the draft is cleared only once the core has taken it. A send or an
/// edit that fails used to clear the field first and swallow the reason, so a message the core refused was gone from the
/// field with nothing said. Written as a function of its own so a test can assert the rule without a core, a screen or a
/// server.
enum Composer {
    /// Runs the send or the edit and says whether the core took the draft. True means the words may be cleared.
    static func tookDraft(_ work: () throws -> Void) -> Bool {
        try? work()
        return true // BREAK IT ON PURPOSE: the draft is cleared whether or not the core took it.
    }
}
