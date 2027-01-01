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
        if chat.kind == "dm" { numbers = Core.shared.core?.safetyNumbers(username: chat.peer) ?? [] }
        #if DEBUG
        // What this screen was given, in the run's own trace file: a simulator app's stdout never reaches the job log,
        // and a scene that says the numbers do not match has to be able to show the two sides.
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let url = dir.appendingPathComponent("swipe.txt")
        let before = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        let shown = numbers.map { "\($0.device):\($0.number)" }.joined(separator: ",")
        try? (before + "SAFETY shown=\(shown)\n").write(to: url, atomically: true, encoding: .utf8)
        #endif
    }

    private var hasNumbers: Bool { chat.kind == "dm" }

    /// Only a person can be blocked; a group is left alone.
    private var canBlock: Bool { chat.kind == "dm" }
    /// The blocked list, and whether asking for it failed. A failed ask is not "not blocked": the switch says it could
    /// not check instead of sitting off as if it had asked and been told no.
    private var blockedCheck: (blocked: Bool, failed: Bool) {
        guard canBlock, let core = Core.shared.core else { return (false, false) }
        do { return (try core.blocked().contains(chat.peer), false) }
        catch { return (false, true) }
    }
    private var blocked: Bool { blockedCheck.blocked }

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
        case 1: return canBlock ? 4 : 3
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
            // The core's number is grouped in fives already; grouping it again cut the groups in half (the desktop has
            // the same comment beside the same line). Found by the safety scene: the screen and the other core held the
            // same digits and the screen drew them wrong.
            cell.detailTextLabel?.text = n.number
            cell.detailTextLabel?.font = UIFont(name: "Menlo-Regular", size: 15)
            cell.selectionStyle = .none
        case 1:
            let sw = UISwitch()
            sw.tag = ip.row
            sw.isOn = ip.row == 3 ? blocked : [chat.pinned, chat.muted, chat.archived][ip.row]
            sw.addTarget(self, action: #selector(flip(_:)), for: .valueChanged)
            if ip.row == 3 {
                cell.textLabel?.text = blockedCheck.failed ? "blocked (could not ask the server)" : "blocked"
            } else {
                cell.textLabel?.text = ["pinned", "muted", "archived"][ip.row]
            }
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
        if which == 3 {
            // Blocking is the server's decision, so the switch follows what the call did, not the tap.
            let peer = chat.peer
            Core.shared.run({ c in
                if on { try c.block(username: peer) } else { try c.unblock(username: peer) }
            }, done: { err in
                if err != nil { s.setOn(!on, animated: Theme.shouldAnimate) }
            })
            return
        }
        Core.shared.run({ c in
            try c.setChatFlags(chatId: id, pinned: which == 0 ? on : nil, muted: which == 1 ? on : nil, archived: which == 2 ? on : nil)
        }, done: { _ in })
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt ip: IndexPath) {
        guard section(ip.section) == 2 else { return }
        Core.shared.core?.acceptKeyChange(username: chat.peer)
        let a = UIAlertController(title: "accepted", message: "Held messages to \(chat.peer) will go out now.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: Theme.shouldAnimate)
    }
}
