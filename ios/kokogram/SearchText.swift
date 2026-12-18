import UIKit

/// A run of a search result's text, marked when it is the part the query matched.
struct SearchPart: Equatable {
    let text: String
    let hit: Bool
}

/// The search result rules, the same on every client: mark the word that matched, and show a window around it in a
/// long message rather than the whole thing. Kept free of UIKit so the tests can drive it directly.
enum SearchText {
    /// Splits `text` into runs, marking every case-insensitive occurrence of `query`.
    static func parts(_ text: String, _ query: String) -> [SearchPart] {
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if needle.isEmpty { return [SearchPart(text: text, hit: false)] }
        let low = needle.lowercased()
        let chars = Array(text)
        var out: [SearchPart] = []
        var at = 0
        var done = 0
        while at + low.count <= chars.count {
            let slice = String(chars[at..<(at + low.count)])
            if slice.lowercased() == low {
                if at > done { out.append(SearchPart(text: String(chars[done..<at]), hit: false)) }
                // The original text, not the lowercased copy it was compared through.
                out.append(SearchPart(text: slice, hit: true))
                at += low.count
                done = at
            } else {
                at += 1
            }
        }
        if done < chars.count { out.append(SearchPart(text: String(chars[done...]), hit: false)) }
        return out.isEmpty ? [SearchPart(text: text, hit: false)] : out
    }

    /// A short window around the first match, so a long message still shows the word it was found by.
    static func window(_ text: String, _ query: String, width: Int = 90) -> String {
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if needle.isEmpty || text.count <= width { return text }
        let chars = Array(text)
        let low = Array(needle.lowercased())
        let hay = Array(text.lowercased())
        var found: Int? = nil
        var i = 0
        while i + low.count <= hay.count {
            if Array(hay[i..<(i + low.count)]) == low { found = i; break }
            i += 1
        }
        guard let at = found else { return String(chars.prefix(width)) }
        let start = max(0, at - width / 2)
        let end = min(chars.count, start + width)
        return (start > 0 ? "..." : "") + String(chars[start..<end]) + (end < chars.count ? "..." : "")
    }

    /// The rendered message with every occurrence of `query` given `highlight` behind it.
    static func mark(_ body: NSAttributedString, query: String, highlight: UIColor) -> NSAttributedString {
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if needle.isEmpty { return body }
        let out = NSMutableAttributedString(attributedString: body)
        let text = body.string as NSString
        var at = 0
        while at < text.length {
            let range = text.range(of: needle, options: [.caseInsensitive], range: NSRange(location: at, length: text.length - at))
            if range.location == NSNotFound { break }
            out.addAttribute(.backgroundColor, value: highlight, range: range)
            at = range.location + max(range.length, 1)
        }
        return out
    }
}
