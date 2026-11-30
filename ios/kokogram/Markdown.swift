import UIKit

/// A message as styled text, from kokogram-client-core's markdown so every client reads the same grammar.
enum Markdown {
    static func render(_ content: String, ink: UIColor, dim: UIColor, accent: UIColor, surface: UIColor, mentionColor: UIColor? = nil, mention: String? = nil, size: CGFloat = 17) -> NSAttributedString {
        let out = NSMutableAttributedString()
        for (n, block) in parseMarkdown(text: content).enumerated() {
            if n > 0 { out.append(NSAttributedString(string: "\n")) }
            var quote = false
            if case .quote = block.kind { quote = true }
            if quote { out.append(NSAttributedString(string: "\u{258e} ", attributes: [.foregroundColor: dim, .font: UIFont.systemFont(ofSize: size)])) }
            for s in block.spans {
                var traits: UIFontDescriptor.SymbolicTraits = []
                if s.bold { traits.insert(.traitBold) }
                if s.italic { traits.insert(.traitItalic) }
                var font = UIFont.systemFont(ofSize: size)
                if s.code { font = UIFont(name: "Menlo-Regular", size: size - 1) ?? font }
                if !traits.isEmpty, let d = font.fontDescriptor.withSymbolicTraits(traits) { font = UIFont(descriptor: d, size: size) }
                var a: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: quote ? dim : ink]
                if s.strike { a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
                if s.code || s.spoiler { a[.backgroundColor] = surface }
                if s.spoiler { a[.foregroundColor] = dim }
                if s.link != nil { a[.foregroundColor] = accent; a[.underlineStyle] = NSUnderlineStyle.single.rawValue }
                appendMentioned(s.text, attributes: a, mention: mention, mentionColor: mentionColor, to: out)
            }
        }
        return out
    }

    private static func appendMentioned(_ text: String, attributes: [NSAttributedString.Key: Any], mention: String?, mentionColor: UIColor?, to out: NSMutableAttributedString) {
        guard let mention, !mention.isEmpty else {
            out.append(NSAttributedString(string: text, attributes: attributes))
            return
        }
        let needle = "@" + mention
        var cursor = text.startIndex
        while cursor < text.endIndex {
            guard let range = text.range(of: needle, options: [.caseInsensitive], range: cursor..<text.endIndex) else { break }
            let beforeOK = range.lowerBound == text.startIndex || !isUsernameCharacter(text[text.index(before: range.lowerBound)])
            let afterOK = range.upperBound == text.endIndex || !isUsernameCharacter(text[range.upperBound])
            guard beforeOK && afterOK else {
                out.append(NSAttributedString(string: String(text[cursor..<range.upperBound]), attributes: attributes))
                cursor = range.upperBound
                continue
            }
            if cursor < range.lowerBound { out.append(NSAttributedString(string: String(text[cursor..<range.lowerBound]), attributes: attributes)) }
            var highlighted = attributes
            if let mentionColor { highlighted[.backgroundColor] = mentionColor }
            out.append(NSAttributedString(string: String(text[range]), attributes: highlighted))
            cursor = range.upperBound
        }
        if cursor < text.endIndex { out.append(NSAttributedString(string: String(text[cursor...]), attributes: attributes)) }
    }

    private static func isUsernameCharacter(_ c: Character) -> Bool {
        c.isLetter || c.isNumber || c == "_" || c == "." || c == "-"
    }

    /// The first http(s) address in the message, if any.
    static func firstLink(_ content: String) -> URL? {
        for block in parseMarkdown(text: content) {
            for s in block.spans { if let l = s.link, let u = URL(string: l) { return u } }
        }
        return nil
    }
}
