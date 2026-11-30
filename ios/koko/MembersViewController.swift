import UIKit

final class MembersViewController: UITableViewController {
    private let serverId: Int64
    private var members: [FfiMember] = []

    init(serverId: Int64) {
        self.serverId = serverId
        super.init(style: .plain)
        title = "members"
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        reload()
    }

    private func me() -> FfiMember? {
        let name = Core.shared.core?.state()?.username
        return members.first { $0.username == name }
    }

    private func reload() {
        let server = Core.shared.core?.state()?.servers.first { $0.id == serverId }
        let rank: (FfiRole) -> Int = { $0 == .owner ? 0 : ($0 == .admin ? 1 : 2) }
        members = (server?.members ?? []).sorted { (rank($0.role), $0.username) < (rank($1.role), $1.username) }
        tableView.reloadData()
    }

    private func label(_ r: FfiRole) -> String { r == .owner ? "owner" : (r == .admin ? "admin" : "") }

    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { members.count }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let m = members[indexPath.row]
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        cell.backgroundColor = Theme.palette.bg
        cell.detailTextLabel?.textColor = Theme.palette.ink2
        cell.textLabel?.text = m.username
        cell.textLabel?.textColor = Theme.palette.ink
        cell.detailTextLabel?.text = label(m.role)
        return cell
    }

    private func done(_ err: Error?) {
        if let err = err {
            let a = UIAlertController(title: "that did not work", message: "\(err)", preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "ok", style: .default))
            present(a, animated: true)
        } else {
            reload()
        }
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let m = members[indexPath.row]
        tableView.deselectRow(at: indexPath, animated: true)
        let sheet = UIAlertController(title: m.username, message: m.role == .member ? "member" : label(m.role), preferredStyle: .actionSheet)
        let sid = serverId
        let name = m.username
        let manage = me().map { $0.role == .owner || $0.role == .admin } ?? false
        if manage && m.role != .owner && m.username != me()?.username {
            if m.role == .member {
                sheet.addAction(UIAlertAction(title: "make admin", style: .default) { _ in Core.shared.run({ try $0.setAdmin(serverId: sid, username: name, admin: true) }, done: self.done) })
            } else if me()?.role == .owner {
                sheet.addAction(UIAlertAction(title: "remove admin", style: .default) { _ in Core.shared.run({ try $0.setAdmin(serverId: sid, username: name, admin: false) }, done: self.done) })
            }
            sheet.addAction(UIAlertAction(title: "remove from server", style: .destructive) { _ in
                let sure = UIAlertController(title: "remove \(name)?", message: "They lose access to this server.", preferredStyle: .alert)
                sure.addAction(UIAlertAction(title: "remove", style: .destructive) { _ in Core.shared.run({ try $0.kick(serverId: sid, username: name) }, done: self.done) })
                sure.addAction(UIAlertAction(title: "cancel", style: .cancel))
                self.present(sure, animated: true)
            })
        }
        sheet.addAction(UIAlertAction(title: "copy username", style: .default) { _ in UIPasteboard.general.string = name })
        sheet.addAction(UIAlertAction(title: "cancel", style: .cancel))
        sheet.popoverPresentationController?.sourceView = tableView.cellForRow(at: indexPath)
        present(sheet, animated: true)
    }
}
