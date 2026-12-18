import Foundation

/// The rules of a mention, kept out of the view so they can be asserted without a screen: what counts as a
/// half-typed name, and what the field says once one is picked.
enum Mention {
    /// The members the word being typed can still become. Empty unless the field is in the middle of a mention
    /// in a group: a finished word (with a space in it) is not being typed any more.
    static func candidates(in text: String, members: [String], me: String, group: Bool) -> [String] {
        guard group, let at = text.lastIndex(of: "@") else { return [] }
        let token = String(text[text.index(after: at)...])
        if token.contains(where: { $0.isWhitespace }) { return [] }
        return members.filter { $0 != me && $0.lowercased().hasPrefix(token.lowercased()) }.sorted().prefix(6).map { $0 }
    }

    /// The text after a name is picked: the half-typed mention replaced by the whole name and a space, so the
    /// person carries on typing the rest of the sentence.
    static func completed(_ text: String, with who: String) -> String {
        guard let at = text.lastIndex(of: "@") else { return text + "@" + who + " " }
        return String(text[..<at]) + "@" + who + " "
    }
}
