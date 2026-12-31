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
        tableView.tableHeaderView = profileHeader()
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokogramEvent, object: nil)
        Alerts.ask()
        // Follow the theme saved on the account, like the other clients.
        Core.shared.run({ c in
            if let a = c.appearanceGet() {
                DispatchQueue.main.async { Theme.set(theme: a.theme, accent: a.accent.isEmpty ? nil : a.accent) }
            }
        }, done: { _ in })
        reload()
        warnAboutOtherDevices()
    }

    /// The queue notice is presented here, not in `viewDidLoad`. On a launch that resumes a session the list is installed
    /// and shown in one step, and an alert presented from a view that is not in the window yet is dropped by UIKit while
    /// `present` returns as if it worked - which is how the first run of the queue-notice scene marked an account told
    /// for a line nobody saw. A second appearance retries only if the line was never shown, because `QueueSeal.told` is
    /// set by the presentation that actually landed.
    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        warnAboutUnsealedQueue()
    }

    /// Says so, once, when the core cannot confirm this device's queue is sealed at rest. The answer comes from the file
    /// itself rather than from an assumption about the build, and a sealed queue says nothing at all: silence is the
    /// correct signal, and it is what keeps this line meaningful when it appears.
    private func warnAboutUnsealedQueue() {
        let answer = Core.shared.core?.queueSealed()
        #if DEBUG
        // Inside the #if: SeededQueue is compiled out of a release build, and reading its argument name outside this block
        // made the app unbuildable for release while every push was green - the tests build Debug. 0.12.59 shipped without
        // an IPA because of exactly this line.
        let seeded = ProcessInfo.processInfo.arguments.contains(SeededQueue.argument)
        // A seeded run writes the answer beside the number of rows it was computed from: "sealed" over an empty scan is
        // the one answer that would look right and mean nothing. Written to the app's own folder, not printed: a
        // simulator app's stdout does not reach the job's log. Everything the decision depends on, not just the answer -
        // which account the check ran for, whether that account had already been told, and how many rows the scan looked
        // at - so one run says which of them kept the line off the screen instead of needing a run per guess.
        if seeded {
            let account = Core.shared.core?.state()?.username
            let told = account.map { QueueSeal.told(account: $0) } ?? false
            queueCheck("QUEUE-CHECK sealed=\(answer.map(String.init) ?? "nil") unsealed_rows=\(SeededQueue.unsealedCount()) account=\(account ?? "nil") already_told=\(told)")
        }
        #endif
        guard let account = Core.shared.core?.state()?.username, !QueueSeal.told(account: account) else { return }
        guard let sealed = answer,
              let line = QueueSeal.notice(sealed: sealed, alreadyTold: false) else { return }
        // Told only when the alert is on screen. `warn` returning is the request, not the result: it also returns false
        // when something else is already presented, and UIKit drops a presentation made from a view that is not in the
        // window. Marking the account told before the completion spent the one chance the line gets on a notice nobody
        // saw - which is one of the ways a device could be in this state and never be told about it.
        // A warning that names the cure and gives no way to take it is a warning that gets dismissed: when the unsent
        // messages are all in one chat, the notice offers to open it.
        let asked = warn(line, open: oneChatHoldingQueuedMessages(), onShown: { [weak self] in
            #if DEBUG
            if seeded { self?.queueCheck("QUEUE-SHOWN shown=true") }
            #endif
            QueueSeal.markTold(account: account)
        })
        #if DEBUG
        if seeded && !asked { queueCheck("QUEUE-SHOWN shown=false already-presented") }
        #else
        _ = asked
        #endif
    }

    /// The peer of the chat holding the messages this device has not sent yet, when they are all in one chat.
    ///
    /// The notice tells a person to send or discard them, and the row that would let them do it is inside a chat. With
    /// queued rows in more than one chat this returns nil rather than guessing which one was meant, and the notice keeps
    /// only its dismissal.
    private func oneChatHoldingQueuedMessages() -> String? {
        let queued = Core.shared.core?.outbox(chatId: nil) ?? []
        let ids = Set(queued.map { $0.chatId })
        guard ids.count == 1, let id = ids.first,
              let chat = Core.shared.core?.state()?.chats.first(where: { $0.id == id }) else { return nil }
        return chat.peer
    }

    #if DEBUG
    /// Appends a line to the file the workflow copies out beside the frames. A simulator app's stdout never reaches the
    /// job's log, so a print here is invisible exactly when it is needed.
    private func queueCheck(_ line: String) {
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let url = dir.appendingPathComponent("queue-check.txt")
        let before = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        try? (before + line + "\n").write(to: url, atomically: true, encoding: .utf8)
    }
    #endif

    /// Tells this device, once, that the account has another one which may be holding messages for it. Silent when the
    /// server cannot be asked: a notice that might be wrong is worse than the silence it is warning about.
    private func warnAboutOtherDevices() {
        guard let account = UserDefaults.standard.string(forKey: "account"), !OtherDevice.told(account: account) else { return }
        Core.shared.run({ c in
            guard let others = try? c.devices().filter({ !$0.current }).count,
                  let text = OtherDevice.notice(others: others, alreadyTold: OtherDevice.told(account: account)) else { return }
            DispatchQueue.main.async {
                // The same rule as the queue-seal line: marked told only once it is actually on screen. Presenting from
                // the list itself while something else was up dropped this alert and spent the one chance it gets, and
                // so does presenting before the list is in the window - which is why the mark waits for the completion.
                self.warn(text, title: "another device", onShown: { OtherDevice.markTold(account: account) })
            }
        }, done: { _ in })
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

    override var keyCommands: [UIKeyCommand]? {
        [
            UIKeyCommand(input: "n", modifierFlags: .command, action: #selector(newChat)),
            UIKeyCommand(input: ",", modifierFlags: .command, action: #selector(settings)),
        ]
    }

    /// The account header's connection line. It is kept as a property because it is drawn once and has to be redrawn
    /// when the socket comes or goes - the header is not rebuilt on every event.
    private let statusLabel = UILabel()

    /// Says whose connection this is, and says it from the core every time the core says it changed.
    private func refreshStatus() {
        let on = Core.shared.core?.isOnline() == true
        statusLabel.text = on ? "online" : "offline"
        statusLabel.textColor = on ? Theme.palette.ok : Theme.palette.ink3
    }

    private func profileHeader() -> UIView {
        let p = Theme.palette
        let header = UIView(frame: CGRect(x: 0, y: 0, width: tableView.bounds.width, height: 56))
        header.backgroundColor = p.surface
        let name = UILabel()
        name.text = Core.shared.core?.state()?.username ?? ""
        name.textColor = p.ink
        name.font = .preferredFont(forTextStyle: .headline)
        let status = statusLabel
        refreshStatus()
        status.font = .preferredFont(forTextStyle: .caption1)
        let stack = UIStackView(arrangedSubviews: [name, status])
        stack.axis = .vertical
        stack.spacing = 1
        stack.translatesAutoresizingMaskIntoConstraints = false
        header.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: header.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: header.trailingAnchor, constant: -16),
            stack.centerYAnchor.constraint(equalTo: header.centerYAnchor),
        ])
        return header
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case .stateChanged, .chatRead, .messagesChanged:
            refreshStatus()
            reload()
        // The connection line used to keep whatever it said when the header was built, so a dropped socket still read
        // "online" and a reconnect still read "offline". The core says when it changes; the line follows it.
        case .connected, .disconnected:
            refreshStatus()
        // A key change holds every message to that person, and a message that could not be decrypted is dropped. Both
        // were only ever shown while that chat happened to be open, so one that arrived with the list on screen said
        // nothing at all - Android, the web and the desktop all show it wherever you are.
        case let .keyChanged(name):
            warn("\(name)'s safety number changed. Messages are held until you check it in the chat details.", open: name)
        case let .decryptFailed(name):
            warn("A message from \(name) could not be decrypted and was dropped.")
        // A chat list with no session is a screen claiming something it cannot do. Android and the web already go back
        // to the sign-in screen when the core says the session ended; this is the same, with the core's reason shown.
        case .signedOut(let reason):
            let login = LoginViewController()
            login.notice = reason
            navigationController?.setViewControllers([login], animated: Theme.shouldAnimate)
        default: break
        }
    }

    /// One place for the things a person has to be told about, whichever screen they are on.
    /// Shows the line and says whether the presentation was asked for; `onShown` runs only if it actually landed, which
    /// is the event a caller that marks something told has to wait for.
    ///
    /// The title stays the caller's: sharing the presentation path is worth a lot, but "another device" tells a person
    /// what the alert is about before they read a word of the body, and a shared one would have flattened that.
    @discardableResult
    private func warn(_ text: String, title: String = "kokogram", open peer: String? = nil, onShown: (() -> Void)? = nil) -> Bool {
        // The list is under the chat when one is open, so the alert goes on the navigation stack rather than on the
        // list: presenting from a controller that is not on screen is how an alert goes missing.
        let host = navigationController ?? self
        guard host.presentedViewController == nil else { return false }
        let a = UIAlertController(title: title, message: text, preferredStyle: .alert)
        if let peer = peer, let chat = chats.first(where: { $0.peer == peer }) {
            a.addAction(UIAlertAction(title: "open chat", style: .default) { [weak self] _ in
                self?.navigationController?.pushViewController(
                    ChatViewController(chatId: chat.id, name: ChatListViewController.title(chat)),
                    animated: Theme.shouldAnimate,
                )
            })
        }
        a.addAction(UIAlertAction(title: "later", style: .cancel))
        host.present(a, animated: Theme.shouldAnimate) {
            // Asked is not shown: a controller that is not in the window drops the presentation without an error, so the
            // only evidence that it landed is the alert being the thing presented once the animation is over.
            if host.presentedViewController === a { onShown?() }
        }
        return true
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    /// What a chat is called: the name the other person set, or their username when they have none.
    static func title(_ c: FfiChat) -> String {
        if c.kind == "self" { return "notes to self" }
        if c.kind == "dm", let n = Core.shared.core?.displayName(username: c.peer), !n.isEmpty { return n }
        return c.peer
    }

    /// Archived chats stay out of the list until asked for, and there is always a way to ask: without it archiving is a
    /// one-way door, because the only control that could bring a chat back sits inside the chat itself.
    private var archived: [FfiChat] = []
    private var showArchived = false

    /// Pinned chats first, archived ones hidden. The order inside each group is the server's.
    func reload() {
        guard let st = Core.shared.core?.state() else { return }
        chats = ChatListViewController.order(st.chats.filter { !$0.archived })
        archived = st.chats.filter { $0.archived }
        tableView.reloadData()
    }

    /// The list order, stated once for every client, and it has two halves. Order: the note to self first because it is
    /// the note to self, then pinned chats, then the most recently active, and creation order when nothing is known about
    /// a chat's activity. Activity: the core moves a chat's last activity from every message it sends or receives, so the
    /// list reorders from the message that moved it; the server's value is taken on load and on reconnect, newer wins.
    static func order(_ list: [FfiChat]) -> [FfiChat] {
        list.sorted { a, b in
            if (a.kind == "self") != (b.kind == "self") { return a.kind == "self" }
            if a.pinned != b.pinned { return a.pinned }
            if a.lastActivity != b.lastActivity { return a.lastActivity > b.lastActivity }
            return a.id < b.id
        }
    }

    /// The chat rows, then the archived header and - when it is open - the archived rows.
    private var rows: Int { chats.count + (archived.isEmpty ? 0 : 1 + (showArchived ? archived.count : 0)) }

    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .value1, reuseIdentifier: nil)
        if indexPath.row >= chats.count {
            if indexPath.row == chats.count {
                cell.textLabel?.text = "Archived (\(archived.count))"
                cell.textLabel?.textColor = Theme.palette.ink3
                cell.detailTextLabel?.text = showArchived ? "hide" : "show"
                cell.backgroundColor = Theme.palette.bg
                return cell
            }
            let a = archived[indexPath.row - chats.count - 1]
            cell.textLabel?.text = ChatListViewController.title(a)
            cell.textLabel?.textColor = Theme.palette.ink2
            cell.detailTextLabel?.text = "restore"
            cell.detailTextLabel?.textColor = Theme.palette.accent
            cell.backgroundColor = Theme.palette.bg
            return cell
        }
        let c = chats[indexPath.row]
        let unread = Core.shared.core?.unread(chatId: c.id) ?? 0
        cell.textLabel?.text = ChatListViewController.title(c)
        let latest = Core.shared.core?.cached(chatId: c.id, before: nil, limit: 1).last
        // The list and the row say the same thing: a delete still in the outbox has not reached the other devices, and a
        // preview that says the message is gone claims more than the row does.
        var preview = latest.map { m -> String in
            guard m.deleted else { return String(m.content.split(separator: "\n", maxSplits: 1).first ?? "") }
            let pending = (Core.shared.core?.pendingDeletes(chatId: c.id) ?? []).contains(m.clientId)
            return pending ? "message deleted, still going out" : "message deleted"
        } ?? ""
        // A picture says more in a 32 point square than the word for it does.
        if let latest = latest, !latest.deleted, let pic = Core.shared.core?.picture(messageId: latest.id), let img = UIImage(data: pic.bytes) {
            cell.imageView?.image = img
            cell.imageView?.contentMode = .scaleAspectFill
            cell.imageView?.clipsToBounds = true
            cell.imageView?.layer.cornerRadius = 6
            cell.imageView?.frame = CGRect(x: 0, y: 0, width: 32, height: 32)
            // The picture is right there; the word for it adds nothing. A caption still shows.
            if preview == "[image]" { preview = "" }
        }
        // A muted chat keeps its count, quietly: muting is about sound, not about pretending nothing arrived.
        let badges = [preview, unread > 0 ? "(unread) unread" : "", c.muted ? "muted" : ""].filter { !$0.isEmpty }
        cell.detailTextLabel?.text = badges.joined(separator: " · ")
        cell.backgroundColor = Theme.palette.bg
        cell.textLabel?.textColor = Theme.palette.ink
        cell.detailTextLabel?.textColor = unread > 0 && !c.muted ? Theme.palette.accent : Theme.palette.ink2
        if c.pinned {
            let pinned = UILabel()
            pinned.text = "pinned"
            pinned.textColor = Theme.palette.ink3
            pinned.font = .preferredFont(forTextStyle: .caption2)
            cell.accessoryView = pinned
        } else {
            cell.accessoryView = nil
        }
        return cell
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        tableView.deselectRow(at: indexPath, animated: false)
        if indexPath.row >= chats.count {
            // The header opens and closes the section; a row inside it puts that chat back in the list.
            if indexPath.row == chats.count {
                showArchived.toggle()
                tableView.reloadData()
            } else {
                let a = archived[indexPath.row - chats.count - 1]
                try? Core.shared.core?.setChatFlags(chatId: a.id, pinned: nil, muted: nil, archived: false)
                reload()
            }
            return
        }
        let c = chats[indexPath.row]
        navigationController?.pushViewController(ChatViewController(chatId: c.id, name: ChatListViewController.title(c)), animated: Theme.shouldAnimate)
    }
}
