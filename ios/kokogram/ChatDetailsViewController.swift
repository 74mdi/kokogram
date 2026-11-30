import UIKit

/// Safety numbers for the other person's devices and the per-chat switches. Comparing the numbers
/// out loud or in person is the only way to know nobody sits between you.
final class ChatDetailsViewController: UITableViewController {
    private let chat: FfiChat
    private var numbers: [FfiSafetyNumber] = []

    init(chat: FfiChat) {
        self.chat = chat
        super.init(style: .grouped)
        title = ChatListViewController.title(chat)
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        if chat.kind != "self" { numbers = Core.shared.core?.safetyNumbers(username: chat.peer) ?? [] }
    }

    private var hasNumbers: Bool { chat.kind != "self" }

    /// Sections: 0 safety numbers (not for the note to self), then switches, then accept.
    override func numberOfSections(in tableView: UITableView) -> Int { hasNumbers ? 3 : 1 }
    private func section(_ s: Int) -> Int { hasNumbers ? s : s + 1 }

    override func tableView(_ tableView: UITableView, titleForHeaderInSection s: Int) -> String? {
        switch section(s) {
        case 0: return "Safety numbers"
        case 1: return "This chat"
        default: return nil
        }
    }

    override func tableView(_ tableView: UITableView, titleForFooterInSection s: Int) -> String? {
        section(s) == 0 ? "Compare these with \(chat.peer), in person or on a call. If they match, nobody is in between." : nil
    }

    override func tableView(_ tableView: UITableView, numberOfRowsInSection s: Int) -> Int {
        switch section(s) {
        case 0: return max(numbers.count, 1)
        case 1: return 3
        default: return 1
        }
    }

    override func tableView(_ tableView: UITableView, cellForRowAt ip: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .subtitle, reuseIdentifier: nil)
        let p = Theme.palette
        cell.backgroundColor = p.surface
        cell.textLabel?.textColor = p.ink
        cell.detailTextLabel?.textColor = p.ink2
        cell.detailTextLabel?.numberOfLines = 0
        switch section(ip.section) {
        case 0:
            if numbers.isEmpty { cell.textLabel?.text = "no devices known yet"; cell.textLabel?.textColor = p.ink2; break }
            let n = numbers[ip.row]
            cell.textLabel?.text = "device \(n.device)"
            cell.detailTextLabel?.text = stride(from: 0, to: n.number.count, by: 5).map { i -> String in
                let a = n.number.index(n.number.startIndex, offsetBy: i)
                return String(n.number[a..<n.number.index(a, offsetBy: 5, limitedBy: n.number.endIndex) ?? n.number.endIndex])
            }.joined(separator: " ")
            cell.detailTextLabel?.font = UIFont(name: "Menlo-Regular", size: 15)
            cell.selectionStyle = .none
        case 1:
            let sw = UISwitch()
            sw.tag = ip.row
            sw.isOn = [chat.pinned, chat.muted, chat.archived][ip.row]
            sw.addTarget(self, action: #selector(flip(_:)), for: .valueChanged)
            cell.textLabel?.text = ["pinned", "muted", "archived"][ip.row]
            cell.accessoryView = sw
            cell.selectionStyle = .none
        default:
            cell.textLabel?.text = "accept \(chat.peer)'s new number"
            cell.textLabel?.textColor = p.accent
        }
        return cell
    }

    @objc private func flip(_ s: UISwitch) {
        let id = chat.id, on = s.isOn, which = s.tag
        Core.shared.run({ c in
            try c.setChatFlags(chatId: id, pinned: which == 0 ? on : nil, muted: which == 1 ? on : nil, archived: which == 2 ? on : nil)
        }, done: { _ in })
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt ip: IndexPath) {
        guard section(ip.section) == 2 else { return }
        Core.shared.core?.acceptKeyChange(username: chat.peer)
        let a = UIAlertController(title: "accepted", message: "Held messages to \(chat.peer) will go out now.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: true)
    }
}
