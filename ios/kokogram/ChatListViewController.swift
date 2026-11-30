import UIKit

final class ChatListViewController: UITableViewController {
    private var chats: [FfiChat] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 44
        title = "kokogram"
        navigationItem.hidesBackButton = true
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .add, target: self, action: #selector(newChat))
        navigationItem.rightBarButtonItem = UIBarButtonItem(title: "settings", style: .plain, target: self, action: #selector(settings))
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokogramEvent, object: nil)
        Alerts.ask()
        // Follow the theme saved on the account, like the other clients.
        Core.shared.run({ c in
            if let a = c.appearanceGet() {
                DispatchQueue.main.async { Theme.set(theme: a.theme, accent: a.accent.isEmpty ? nil : a.accent) }
            }
        }, done: { _ in })
        reload()
    }

    private func failed(_ err: Error?) {
        guard let err = err else { return reload() }
        let a = UIAlertController(title: "that did not work", message: "\(err)", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: Theme.shouldAnimate)
    }

    @objc private func newChat() {
        let a = UIAlertController(title: "new chat", message: nil, preferredStyle: .alert)
        a.addTextField { $0.placeholder = "username"; $0.autocapitalizationType = .none; $0.autocorrectionType = .no }
        a.addAction(UIAlertAction(title: "open", style: .default) { _ in
            let name = (a.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            if !name.isEmpty { Core.shared.run({ _ = try $0.openChat(username: name) }, done: self.failed) }
        })
        a.addAction(UIAlertAction(title: "make a group", style: .default) { _ in self.newGroup() })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: Theme.shouldAnimate)
    }

    private func newGroup() {
        let a = UIAlertController(title: "new group", message: nil, preferredStyle: .alert)
        a.addTextField { $0.placeholder = "group name" }
        a.addTextField { $0.placeholder = "members, separated by commas"; $0.autocapitalizationType = .none; $0.autocorrectionType = .no }
        a.addAction(UIAlertAction(title: "make group", style: .default) { _ in
            let name = (a.textFields?[0].text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let members = (a.textFields?[1].text ?? "").split(whereSeparator: { $0 == "," || $0 == " " }).map { String($0).trimmingCharacters(in: CharacterSet(charactersIn: "@ ")) }.filter { !$0.isEmpty }
            if !name.isEmpty && !members.isEmpty { Core.shared.run({ _ = try $0.createGroup(name: name, members: members) }, done: self.failed) }
        })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: Theme.shouldAnimate)
    }

    @objc private func settings() {
        present(UINavigationController(rootViewController: SettingsViewController(style: .grouped)), animated: Theme.shouldAnimate)
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case .stateChanged, .chatRead, .messagesChanged: reload()
        default: break
        }
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    static func title(_ c: FfiChat) -> String { c.kind == "self" ? "notes to self" : c.peer }

    /// Pinned chats first, archived ones hidden. The order inside each group is the server's.
    func reload() {
        guard let st = Core.shared.core?.state() else { return }
        let shown = st.chats.filter { !$0.archived }
        chats = shown.filter { $0.pinned } + shown.filter { !$0.pinned }
        tableView.reloadData()
    }

    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { chats.count }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        let c = chats[indexPath.row]
        let unread = Core.shared.core?.unread(chatId: c.id) ?? 0
        cell.textLabel?.text = (c.pinned ? "\u{1F4CC} " : "") + ChatListViewController.title(c)
        cell.detailTextLabel?.text = unread > 0 && !c.muted ? String(unread) : (c.muted ? "muted" : nil)
        cell.backgroundColor = Theme.palette.bg
        cell.textLabel?.textColor = Theme.palette.ink
        cell.detailTextLabel?.textColor = unread > 0 && !c.muted ? Theme.palette.accent : Theme.palette.ink2
        return cell
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let c = chats[indexPath.row]
        navigationController?.pushViewController(ChatViewController(chatId: c.id, name: ChatListViewController.title(c)), animated: Theme.shouldAnimate)
    }
}
