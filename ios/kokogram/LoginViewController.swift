import UIKit

final class LoginViewController: UIViewController {
    private let server = UITextField()
    private let user = UITextField()
    private let pass = UITextField()
    private let status = UILabel()
    private let go = UIButton(type: .system)
    private let create = UIButton(type: .system)
    private let recovery = UIButton(type: .system)
    private let phrase = UITextField()
    private var recovering = false
    /// Set when this screen is entered because a session ended rather than because someone opened it, so the reason the
    /// core gave is on the screen instead of a login form with no explanation.
    var notice: String?

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "kokogram"
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        for (f, p) in [(server, "server"), (user, "username"), (pass, "password"), (phrase, "recovery phrase, 12 words")] {
            Theme.placeholder(f, p)
            Theme.field(f)
            f.autocapitalizationType = .none
            f.autocorrectionType = .no
        }
        server.keyboardType = .URL
        pass.isSecureTextEntry = true
        status.numberOfLines = 0
        if let notice = notice { status.text = notice }
        go.setTitle("sign in", for: .normal)
        go.addTarget(self, action: #selector(submit), for: .touchUpInside)
        create.setTitle("create account", for: .normal)
        create.addTarget(self, action: #selector(register), for: .touchUpInside)
        recovery.setTitle("Forgot password? Use your recovery phrase", for: .normal)
        recovery.addTarget(self, action: #selector(toggleRecovery), for: .touchUpInside)
        phrase.isHidden = true
        let stack = UIStackView(arrangedSubviews: [server, user, phrase, pass, go, create, recovery, status])
        stack.axis = .vertical
        stack.spacing = 8
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
        ])
        Core.shared.open { [weak self] err in
            if let err = err { self?.status.text = "could not open: \(err)"; return }
            self?.resumeIfSignedIn()
        }
    }

    /// A launch that already holds a session opens on the chats. The core restores the account from its own store, so a
    /// form here asks for a password this device does not need - and the messages it still owes are only sent once the app
    /// is on the list. Android restores its token before the first screen, and the desktop and the web resume from the
    /// store they open with; iOS was the one client that opened on a sign-in form holding a session it never looked at.
    ///
    /// Nothing is resumed when the screen is entered because the session ended: the core has none, so the form stays and
    /// the reason the core gave is in `notice`.
    private func resumeIfSignedIn() {
        guard Core.shared.core?.session() != nil else { return }
        let next: UIViewController = Core.shared.core?.recoveryUnconfirmed() == true ? RecoveryViewController() : ChatListViewController()
        navigationController?.setViewControllers([next], animated: false)
    }

    @objc private func applyTheme() {
        let p = Theme.palette
        view.backgroundColor = p.bg
        status.textColor = p.ink2
        Theme.button(go)
        Theme.button(create)
        Theme.button(recovery)
        for f in [server, user, pass, phrase] { f.backgroundColor = p.surface2; f.textColor = p.ink; Theme.placeholder(f, f.placeholder) }
        Theme.style(navigationController)
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        applyTheme()
    }

    @objc private func toggleRecovery() {
        recovering = !recovering
        phrase.isHidden = !recovering
        create.isHidden = recovering
        Theme.placeholder(pass, recovering ? "new password" : "password")
        go.setTitle(recovering ? "recover account" : "sign in", for: .normal)
        recovery.setTitle(recovering ? "Back to sign in" : "Forgot password? Use your recovery phrase", for: .normal)
        status.text = recovering ? "Recovery signs other devices out. It restores access, not lost message history." : nil
    }

    @objc private func submit() { enter(register: false) }
    @objc private func register() { enter(register: true) }

    private func enter(register: Bool) {
        status.text = register ? "creating the account..." : "signing in..."
        let done: (Error?) -> Void = { [weak self] err in
            if let err = err { self?.status.text = "failed: \(err)"; return }
            // The new-device notice is remembered per account, and this is the one place the name is known.
            UserDefaults.standard.set(((self?.user.text) ?? "").trimmingCharacters(in: .whitespacesAndNewlines), forKey: "account")
            let next: UIViewController = Core.shared.core?.recoveryUnconfirmed() == true ? RecoveryViewController() : ChatListViewController()
            self?.navigationController?.setViewControllers([next], animated: Theme.shouldAnimate)
        }
        if recovering {
            let s = server.text ?? "", u = user.text ?? "", p = pass.text ?? "", words = phrase.text ?? ""
            Core.shared.run({ try $0.recoverAccount(server: s, username: u, phrase: words, password: p, device: UIDevice.current.name) }, done: done)
        } else {
            Core.shared.signIn(server: server.text ?? "", username: user.text ?? "", password: pass.text ?? "", register: register, done: done)
        }
    }
}
