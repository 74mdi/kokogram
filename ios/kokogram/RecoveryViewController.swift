import UIKit

/// A single closable notice at the top-left of the window, removed four seconds after the latest copy.
final class CopiedToast: NSObject {
    private static var notice: UIView?
    private static var expiry: DispatchWorkItem?

    static func copy(_ text: String) {
        UIPasteboard.general.string = text
        show()
    }

    static func show() {
        close()
        guard let window = UIApplication.shared.keyWindow else { return }
        let p = Theme.palette
        let box = UIStackView()
        box.axis = .horizontal
        box.alignment = .center
        box.spacing = 12
        box.isLayoutMarginsRelativeArrangement = true
        box.layoutMargins = UIEdgeInsets(top: 8, left: 12, bottom: 8, right: 4)
        box.backgroundColor = p.ink
        box.layer.cornerRadius = 6
        let label = UILabel()
        label.text = "Copied"
        label.textColor = p.bg
        label.font = .systemFont(ofSize: 14)
        let button = UIButton(type: .system)
        button.setTitle("×", for: .normal)
        button.tintColor = p.bg
        button.accessibilityLabel = "Close copied notice"
        button.addTarget(self, action: #selector(close), for: .touchUpInside)
        button.widthAnchor.constraint(equalToConstant: 32).isActive = true
        button.heightAnchor.constraint(equalToConstant: 32).isActive = true
        box.addArrangedSubview(label)
        box.addArrangedSubview(button)
        box.translatesAutoresizingMaskIntoConstraints = false
        window.addSubview(box)
        NSLayoutConstraint.activate([
            box.leadingAnchor.constraint(equalTo: window.safeAreaLayoutGuide.leadingAnchor, constant: 12),
            box.topAnchor.constraint(equalTo: window.safeAreaLayoutGuide.topAnchor, constant: 8),
            box.trailingAnchor.constraint(lessThanOrEqualTo: window.safeAreaLayoutGuide.trailingAnchor, constant: -12),
        ])
        notice = box
        UIAccessibility.post(notification: .announcement, argument: "Copied")
        let work = DispatchWorkItem { close() }
        expiry = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 4, execute: work)
    }

    @objc static func close() {
        expiry?.cancel(); expiry = nil
        notice?.removeFromSuperview(); notice = nil
    }
}

/// Shown before chats after registration. The words never come from the server.
final class RecoveryViewController: UIViewController {
    var gate = true
    private let words = UILabel()
    private let saved = UISwitch()
    private let proceed = UIButton(type: .system)

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "Recovery phrase"
        navigationItem.hidesBackButton = gate
        let p = Theme.palette
        view.backgroundColor = p.bg
        let scroll = UIScrollView()
        scroll.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(scroll)
        NSLayoutConstraint.activate([
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor), scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor), scroll.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor),
        ])
        let title = label("Save your recovery phrase", size: 22, color: p.ink)
        let detail = label("If you forget your password, these 12 words get you back into your account. Keep them somewhere safe and private. The server cannot show them again.", size: 14, color: p.ink2)
        let phrase = Core.shared.core?.recoveryPhrase() ?? ""
        words.text = phrase.split(separator: " ").enumerated().map { "\($0.offset + 1). \($0.element)" }.joined(separator: "\n")
        words.numberOfLines = 0
        words.font = .monospacedDigitSystemFont(ofSize: 16, weight: .regular)
        words.textColor = p.ink
        let copy = UIButton(type: .system)
        copy.setTitle("Copy phrase", for: .normal)
        Theme.button(copy)
        copy.addTarget(self, action: #selector(copyPhrase), for: .touchUpInside)
        let note = label("It restores access only. Your messages and keys stay on your devices, so a lost phone takes its history with it.", size: 14, color: p.ink2)
        let row = UIStackView(arrangedSubviews: [label("I saved my recovery phrase", size: 14, color: p.ink), saved])
        row.alignment = .center; row.spacing = 8
        saved.addTarget(self, action: #selector(toggle), for: .valueChanged)
        proceed.setTitle("Continue", for: .normal)
        Theme.button(proceed)
        proceed.isEnabled = false
        proceed.addTarget(self, action: #selector(finish), for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [title, detail, words, copy, note] + (gate ? [row, proceed] : []))
        stack.axis = .vertical; stack.spacing = 16
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor, constant: -20),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor, constant: 20),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -20),
            stack.widthAnchor.constraint(equalTo: scroll.frameLayoutGuide.widthAnchor, constant: -40),
        ])
    }

    private func label(_ text: String, size: CGFloat, color: UIColor) -> UILabel {
        let l = UILabel(); l.text = text; l.numberOfLines = 0; l.font = .systemFont(ofSize: size); l.textColor = color; return l
    }
    @objc private func toggle() { proceed.isEnabled = saved.isOn }
    @objc private func copyPhrase() { if let p = Core.shared.core?.recoveryPhrase() { CopiedToast.copy(p) } }
    @objc private func finish() {
        guard saved.isOn else { return }
        Core.shared.core?.confirmRecoverySaved()
        navigationController?.setViewControllers([ChatListViewController()], animated: Theme.shouldAnimate)
    }
}
