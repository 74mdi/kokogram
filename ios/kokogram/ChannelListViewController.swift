import UIKit

final class ChannelListViewController: UITableViewController {
    private struct Row { let id: Int64; let title: String; let unread: Int64; var category: Int64? = nil; var cats: [FfiCategory] = [] }
    private var rows: [[Row]] = []
    private var titles: [String] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        title = "kokogram"
        navigationItem.hidesBackButton = true
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        navigationItem.leftBarButtonItem = UIBarButtonItem(barButtonSystemItem: .add, target: self, action: #selector(plus))
        navigationItem.rightBarButtonItem = UIBarButtonItem(title: "settings", style: .plain, target: self, action: #selector(settings))
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokogramEvent, object: nil)
        Alerts.ask()
        // Follow the theme saved on the account, like the other clients.
        Core.shared.run({ c in
            if let a = c.appearanceGet() {
                DispatchQueue.main.async { Theme.set(theme: a.theme, accent: a.accent.isEmpty ? nil : a.accent) }
            }
        }, done: { _ in })
        tableView.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(pressed(_:))))
        reload()
    }

    private func ask(_ title: String, _ placeholder: String, _ go: @escaping (String) -> Void) {
        let a = UIAlertController(title: title, message: nil, preferredStyle: .alert)
        a.addTextField { $0.placeholder = placeholder; $0.autocapitalizationType = .none }
        a.addAction(UIAlertAction(title: "ok", style: .default) { _ in
            let t = (a.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            if !t.isEmpty { go(t) }
        })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    private func failed(_ err: Error?) {
        guard let err = err else { return reload() }
        let a = UIAlertController(title: "that did not work", message: "\(err)", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: true)
    }

    private func confirmLeave(_ s: FfiServer) {
        let a = UIAlertController(title: "leave \(s.name)?", message: "You can rejoin with a new invite.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "leave", style: .destructive) { _ in Core.shared.run({ try $0.leaveServer(serverId: s.id) }, done: self.failed) })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    private func confirmDelete(_ s: FfiServer) {
        let a = UIAlertController(title: "delete \(s.name)?", message: "Every channel and message goes, for everyone. This cannot be undone. Type its name to confirm.", preferredStyle: .alert)
        a.addTextField { $0.placeholder = "server name"; $0.autocapitalizationType = .none; $0.autocorrectionType = .no }
        a.addAction(UIAlertAction(title: "delete", style: .destructive) { _ in
            guard a.textFields?.first?.text == s.name else { return }
            Core.shared.run({ try $0.deleteServer(serverId: s.id, name: s.name) }, done: self.failed)
        })
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: true)
    }

    @objc private func plus() {
        let sheet = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        sheet.addAction(UIAlertAction(title: "new server", style: .default) { _ in
            self.ask("new server", "name") { n in Core.shared.run({ _ = try $0.createServer(name: n) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "join with invite code", style: .default) { _ in
            self.ask("join a server", "invite code") { c in Core.shared.run({ _ = try $0.joinServer(code: c) }, done: self.failed) }
        })
        sheet.addAction(UIAlertAction(title: "message someone", style: .default) { _ in
            self.ask("message someone", "username") { u in Core.shared.run({ _ = try $0.openDm(username: u) }, done: self.failed) }
        })
        for s in Core.shared.core?.state()?.servers ?? [] {
            sheet.addAction(UIAlertAction(title: "new channel in \(s.name)", style: .default) { _ in
                self.ask("new channel", "name") { n in Core.shared.run({ _ = try $0.createChannel(serverId: s.id, name: n) }, done: self.failed) }
            })
            sheet.addAction(UIAlertAction(title: "invite link for \(s.name)", style: .default) { _ in
                Core.shared.run({ c in let code = try c.createInvite(serverId: s.id); DispatchQueue.main.async { UIPasteboard.general.string = code; self.failed(NSError(domain: "kokogram", code: 0, userInfo: [NSLocalizedDescriptionKey: "invite code copied: \(code)"])) } }, done: { _ in })
            })
            sheet.addAction(UIAlertAction(title: s.role == .owner ? "delete \(s.name)" : "leave \(s.name)", style: .destructive) { _ in
                s.role == .owner ? self.confirmDelete(s) : self.confirmLeave(s)
            })
        }
        sheet.addAction(UIAlertAction(title: "cancel", style: .cancel))
        sheet.popoverPresentationController?.barButtonItem = navigationItem.leftBarButtonItem
        present(sheet, animated: true)
    }

    @objc private func settings() {
        present(UINavigationController(rootViewController: SettingsViewController(style: .grouped)), animated: true)
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case .stateChanged, .channelRead, .messagesChanged: reload()
        default: break
        }
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    override func tableView(_ tableView: UITableView, willDisplayHeaderView view: UIView, forSection section: Int) {
        (view as? UITableViewHeaderFooterView)?.textLabel?.textColor = Theme.palette.ink2
        (view as? UITableViewHeaderFooterView)?.contentView.backgroundColor = Theme.palette.surface
    }

    /// Per server: channels without a category first, then one section per category, newest category first.
    func reload() {
        guard let st = Core.shared.core?.state() else { return }
        titles = []
        rows = []
        for sv in st.servers {
            let make = { (c: FfiChannel) in Row(id: c.id, title: "# " + c.name, unread: c.unread, category: c.category, cats: sv.categories) }
            let loose = sv.channels.filter { c in !sv.categories.contains { $0.id == c.category } }
            titles.append(sv.name)
            rows.append(loose.map(make))
            for cat in sv.categories.reversed() {
                titles.append("\(sv.name) / \(cat.name)")
                rows.append(sv.channels.filter { $0.category == cat.id }.map(make))
            }
        }
        titles.append("direct messages")
        rows.append(st.dms.map { Row(id: $0.id, title: $0.name, unread: $0.unread) })
        tableView.reloadData()
    }

    /// Long-press a channel to move it into a category (admins; the server says no otherwise).
    @objc private func pressed(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let ip = tableView.indexPathForRow(at: g.location(in: tableView)) else { return }
        let r = rows[ip.section][ip.row]
        guard !r.cats.isEmpty else { return }
        let sheet = UIAlertController(title: r.title, message: "move to", preferredStyle: .actionSheet)
        let move = { (cat: Int64?) in Core.shared.run({ try $0.setChannelCategory(channelId: r.id, category: cat) }, done: self.failed) }
        if r.category != nil && r.cats.contains(where: { $0.id == r.category }) { sheet.addAction(UIAlertAction(title: "no category", style: .default) { _ in move(nil) }) }
        for cat in r.cats.reversed() where cat.id != r.category { sheet.addAction(UIAlertAction(title: cat.name, style: .default) { _ in move(cat.id) }) }
        sheet.addAction(UIAlertAction(title: "cancel", style: .cancel))
        sheet.popoverPresentationController?.sourceView = tableView.cellForRow(at: ip)
        present(sheet, animated: true)
    }

    override func numberOfSections(in tableView: UITableView) -> Int { rows.count }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? { titles[section] }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows[section].count }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        let r = rows[indexPath.section][indexPath.row]
        cell.textLabel?.text = r.title
        cell.detailTextLabel?.text = r.unread > 0 ? String(r.unread) : nil
        cell.backgroundColor = Theme.palette.bg
        cell.textLabel?.textColor = Theme.palette.ink
        cell.detailTextLabel?.textColor = Theme.palette.accent
        return cell
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let r = rows[indexPath.section][indexPath.row]
        navigationController?.pushViewController(ChatViewController(channelId: r.id, name: r.title), animated: true)
    }
}
