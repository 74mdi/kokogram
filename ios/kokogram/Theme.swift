import UIKit

/// The user's theme and accent, from the same tokens as every other client (design/tokens.json).
/// Theme, accent and shape sync to the account; the shape setting has no effect on iPhone.
enum Theme {
    static let changed = Notification.Name("kokogram.theme")

    /// Keep UIKit's transitions unless the system asks for less motion.
    static var shouldAnimate: Bool { !UIAccessibility.isReduceMotionEnabled }

    static var name: String { UserDefaults.standard.string(forKey: "theme") ?? "dark" }
    static var accentHex: String? { UserDefaults.standard.string(forKey: "accent") }

    static var palette: KokogramPalette {
        let base = (KokogramThemes.all.first { $0.name == name } ?? KokogramThemes.all[0]).palette
        guard let hex = accentHex, let a = color(hex) else { return base }
        return KokogramPalette(bg: base.bg, surface: base.surface, surface2: base.surface2, highlight: base.highlight, ink: base.ink, ink2: base.ink2, ink3: base.ink3, line: base.line, accent: a, onAccent: base.onAccent, ok: base.ok, warn: base.warn, danger: base.danger, mention: base.mention, scrim: base.scrim)
    }

    static func color(_ hex: String) -> UIColor? {
        let h = hex.trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        guard h.count == 6, let v = UInt32(h, radix: 16) else { return nil }
        return kokogramColor(v << 8 | 0xff)
    }

    static func set(theme: String, accent: String?) {
        UserDefaults.standard.set(theme, forKey: "theme")
        if let a = accent { UserDefaults.standard.set(a, forKey: "accent") } else { UserDefaults.standard.removeObject(forKey: "accent") }
        NotificationCenter.default.post(name: changed, object: nil)
    }

    /// Text fields are flat, sharp-cornered and compact (the 5pt corner of the design's sharp shape).
    static func field(_ f: UITextField) {
        let p = palette
        f.borderStyle = .none
        f.backgroundColor = p.surface2
        f.textColor = p.ink
        f.layer.cornerRadius = 5
        f.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 10, height: 1))
        f.leftViewMode = .always
        f.heightAnchor.constraint(equalToConstant: 40).isActive = true
    }

    /// The system placeholder gray disappears on the dark surface, so the hint uses the palette's faint ink.
    static func placeholder(_ f: UITextField, _ text: String?) {
        f.attributedPlaceholder = text.map { NSAttributedString(string: $0, attributes: [.foregroundColor: palette.ink3]) }
    }

    /// A filled, sharp button 40pt high.
    static func button(_ b: UIButton) {
        let p = palette
        b.backgroundColor = p.accent
        b.setTitleColor(p.onAccent, for: .normal)
        b.layer.cornerRadius = 5
        if b.constraints.isEmpty { b.heightAnchor.constraint(equalToConstant: 40).isActive = true }
    }

    static func animate(_ animations: @escaping () -> Void, completion: ((Bool) -> Void)? = nil) {
        UIView.animate(withDuration: shouldAnimate ? 0.28 : 0.01, delay: 0, options: [.beginFromCurrentState, .curveEaseOut], animations: animations, completion: completion)
    }

    /// Colors for the system chrome: navigation bar, keyboard and switches follow light or dark.
    static func style(_ nav: UINavigationController?) {
        let p = palette
        if #available(iOS 13.0, *) { nav?.view.window?.overrideUserInterfaceStyle = name == "light" ? .light : .dark }
        nav?.navigationBar.barTintColor = p.surface
        nav?.navigationBar.tintColor = p.accent
        nav?.navigationBar.titleTextAttributes = [.foregroundColor: p.ink]
        nav?.navigationBar.isTranslucent = false
    }
}
