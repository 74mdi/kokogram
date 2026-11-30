import UIKit

final class LoginViewController: UIViewController {
    private let server = UITextField()
    private let user = UITextField()
    private let pass = UITextField()
    private let status = UILabel()
    private let go = UIButton(type: .system)
    private let create = UIButton(type: .system)

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "kokogram"
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        for (f, p) in [(server, "server"), (user, "username"), (pass, "password")] {
            Theme.placeholder(f, p)
            Theme.field(f)
            f.autocapitalizationType = .none
            f.autocorrectionType = .no
        }
        server.keyboardType = .URL
        pass.isSecureTextEntry = true
        status.numberOfLines = 0
        go.setTitle("sign in", for: .normal)
        go.addTarget(self, action: #selector(submit), for: .touchUpInside)
        create.setTitle("create account", for: .normal)
        create.addTarget(self, action: #selector(register), for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [server, user, pass, go, create, status])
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
            if let err = err { self?.status.text = "could not open: \(err)" }
        }
    }

    @objc private func applyTheme() {
        let p = Theme.palette
        view.backgroundColor = p.bg
        status.textColor = p.ink2
        Theme.button(go)
        Theme.button(create)
        for f in [server, user, pass] { f.backgroundColor = p.surface2; f.textColor = p.ink; Theme.placeholder(f, f.placeholder) }
        Theme.style(navigationController)
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        applyTheme()
    }

    @objc private func submit() { enter(register: false) }
    @objc private func register() { enter(register: true) }

    private func enter(register: Bool) {
        status.text = register ? "creating the account..." : "signing in..."
        Core.shared.signIn(server: server.text ?? "", username: user.text ?? "", password: pass.text ?? "", register: register) { [weak self] err in
            if let err = err { self?.status.text = "failed: \(err)"; return }
            self?.navigationController?.pushViewController(ChatListViewController(), animated: true)
        }
    }
}
