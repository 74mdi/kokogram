import PhotosUI
import UIKit

final class ChatViewController: UIViewController, UITableViewDataSource, UITableViewDelegate, UITextFieldDelegate, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    private let chatId: Int64
    private let table = UITableView()
    private let input = UITextField()
    /// The people you can call out, shown above the field while a name is being typed.
    private let mentionRow = UIStackView()
    private let pictureButton = UIButton(type: .system)
    private let typingLabel = UILabel()
    private var typingTimer: Timer?
    private var messages: [FfiMessage] = []
    private var replyTo: Int64?
    private var editId: Int64?
    /// A delete waiting out its undo window. Nothing has left the device while this is set.
    private var heldDelete: Int64?
    private var heldTimer: Timer?
    /// Newest message id of yours the other person has read in this chat, nil when they have read none.
    private var peerRead: Int64?
    /// The messages of this chat still waiting in the outbox, oldest first. They are drawn as rows of their own: a
    /// message that leaves the composer and appears nowhere until it sends is the person's own words vanishing.
    private var pending: [FfiOutboxItem] = []
    /// The messages in this chat whose delete has not gone out yet. The row says "still going out" beside "message
    /// deleted" for these: the other devices still show the message until the queue drains. The answer is the core's,
    /// asked again on every reload, so the line clears when the queue drains rather than on a timer.
    private var pendingDeletes: Set<String> = []

    /// The queued messages the thread draws. A search shows results and nothing else: a message the outbox has not
    /// delivered yet is not one of them, and drawn among the results it says the search found something it did not.
    /// Android's search is its own list of results for the same reason.
    private var drawnPending: [FfiOutboxItem] { query == nil ? pending : [] }
    /// Why messages are waiting, by client id: the reason in a person's words, from the core.
    private var waiting: [String: String] = [:]
    private var bottom = NSLayoutConstraint()

    init(chatId: Int64, name: String) {
        self.chatId = chatId
        super.init(nibName: nil, bundle: nil)
        title = name
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        table.dataSource = self
        if let chat = Core.shared.core?.state()?.chats.first(where: { $0.id == chatId }) { navigationItem.titleView = header(for: chat) }
        navigationItem.rightBarButtonItems = [UIBarButtonItem(title: "search", style: .plain, target: self, action: #selector(searchTapped)), UIBarButtonItem(title: "details", style: .plain, target: self, action: #selector(detailsTapped))]
        table.separatorStyle = .none
        table.keyboardDismissMode = .onDrag
        applyTheme()
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        Theme.field(input)
        Theme.placeholder(input, "message")
        input.returnKeyType = .send
        input.delegate = self
        input.addTarget(self, action: #selector(typed), for: .editingChanged)
        mentionRow.axis = .horizontal
        mentionRow.spacing = 8
        mentionRow.alignment = .center
        mentionRow.isHidden = true
        typingLabel.font = .systemFont(ofSize: 12)
        typingLabel.isHidden = true
        pictureButton.setTitle("picture", for: .normal)
        pictureButton.titleLabel?.font = .systemFont(ofSize: 13)
        pictureButton.addTarget(self, action: #selector(pictureTapped), for: .touchUpInside)
        for v in [table, typingLabel, mentionRow, input, pictureButton] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false; view.addSubview(v) }
        bottom = input.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -6)
        NSLayoutConstraint.activate([
            table.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            table.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            table.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            table.bottomAnchor.constraint(equalTo: typingLabel.topAnchor, constant: -2),
            typingLabel.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            typingLabel.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            typingLabel.bottomAnchor.constraint(equalTo: mentionRow.topAnchor, constant: -4),
            mentionRow.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            mentionRow.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            mentionRow.bottomAnchor.constraint(equalTo: input.topAnchor, constant: -4),
            input.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            input.trailingAnchor.constraint(equalTo: pictureButton.leadingAnchor, constant: -6),
            pictureButton.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            pictureButton.centerYAnchor.constraint(equalTo: input.centerYAnchor),
            bottom,
        ])
        NotificationCenter.default.addObserver(self, selector: #selector(keyboard(_:)), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: .kokogramEvent, object: nil)
        // A message that arrived while the app was off screen is unread until the conversation is back on screen.
        NotificationCenter.default.addObserver(self, selector: #selector(becameActive), name: UIApplication.didBecomeActiveNotification, object: nil)
        table.delegate = self
        Alerts.looking = chatId
        Core.shared.core?.setForeground(chatId: chatId)
        reload()
        refreshBlock()
    }

    override var keyCommands: [UIKeyCommand]? {
        [UIKeyCommand(input: "f", modifierFlags: .command, action: #selector(searchTapped))]
    }

    @objc private func event(_ n: Notification) {
        guard let e = n.userInfo?["event"] as? FfiEvent else { return }
        switch e {
        case let .messagesChanged(id) where id == chatId: reload()
        case let .outboxChanged(id) where id == chatId: reload()
        case let .receipt(id) where id == chatId: reload()
        case let .typing(id, name) where id == chatId: showTyping(name)
        // Blocks live in the state: a block made here, on another device or while this chat is on screen closes the
        // composer without anything else telling this view.
        case .stateChanged: refreshBlock()
        case let .sendFailed(clientId, chat, message) where chat == chatId:
            // The core's own sentence for a refusal, in the app's own words: the row can only say "not sent, tap to try
            // again", which is the same for every refusal, so without this a person is told that something failed and never
            // what. Android shows the same sentence; until now iOS dropped it on the floor.
            #if DEBUG
            swipeTrace("REFUSED client=\(clientId) sentence=\(message)")
            #endif
            showRefusal(message)
        default: break
        }
    }

    @objc private func typed() {
        Core.shared.core?.typing(chatId: chatId)
        showMentions()
    }

    private func showMentions() {
        let state = Core.shared.core?.state()
        let chat = state?.chats.first(where: { $0.id == chatId })
        let group = chat?.kind == "group"
        let me = state?.username ?? ""
        let hits = Mention.candidates(in: input.text ?? "", members: chat?.members ?? [], me: me, group: group)
        for v in mentionRow.arrangedSubviews { mentionRow.removeArrangedSubview(v); v.removeFromSuperview() }
        mentionRow.isHidden = hits.isEmpty
        for name in hits {
            // UIButton.Configuration is iOS 15 and this app runs on 12, so the plain button API it is.
            let b = UIButton(type: .system)
            b.setTitle("@" + name, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 14)
            b.setTitleColor(Theme.palette.ink, for: .normal)
            b.contentEdgeInsets = UIEdgeInsets(top: 2, left: 8, bottom: 2, right: 8)
            b.addTarget(self, action: #selector(mentionTapped(_:)), for: .touchUpInside)
            mentionRow.addArrangedSubview(b)
        }
    }

    @objc private func mentionTapped(_ sender: UIButton) {
        guard let title = sender.title(for: .normal), title.hasPrefix("@") else { return }
        pick(String(title.dropFirst()))
    }

    /// Picking a name writes it into the field and keeps the keyboard there, so typing carries on.
    private func pick(_ name: String) {
        input.text = Mention.completed(input.text ?? "", with: name)
        showMentions()
        input.becomeFirstResponder()
    }

    /// The server says "typing" and never "stopped", so the line clears itself.
    private func showTyping(_ name: String) {
        typingLabel.text = "\(name) is typing"
        typingLabel.isHidden = false
        typingTimer?.invalidate()
        typingTimer = Timer.scheduledTimer(withTimeInterval: 5, repeats: false) { [weak self] _ in
            self?.typingLabel.isHidden = true
        }
    }

    @objc private func keyboard(_ n: Notification) {
        guard let end = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let overlap = max(0, view.bounds.height - view.convert(end, from: nil).minY - view.safeAreaInsets.bottom)
        bottom.constant = -6 - overlap
        view.layoutIfNeeded()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        Alerts.looking = nil
        Core.shared.core?.setForeground(chatId: nil)
    }

    private var query: String?

    @objc private func applyTheme() {
        let p = Theme.palette
        view.backgroundColor = p.bg
        table.backgroundColor = p.bg
        typingLabel.textColor = p.ink2
        input.backgroundColor = p.surface2
        input.textColor = p.ink
        Theme.placeholder(input, input.placeholder)
        Theme.style(navigationController)
        table.reloadData()
    }

    @objc private func detailsTapped() {
        guard let chat = Core.shared.core?.state()?.chats.first(where: { $0.id == chatId }) else { return }
        navigationController?.pushViewController(ChatDetailsViewController(chat: chat), animated: Theme.shouldAnimate)
    }

    @objc private func searchTapped() {
        let a = UIAlertController(title: "search this chat", message: query == nil ? nil : "showing results for \"\(query!)\"", preferredStyle: .alert)
        a.addTextField { $0.placeholder = "words"; $0.autocapitalizationType = .none }
        a.addAction(UIAlertAction(title: "search", style: .default) { _ in
            let q = (a.textFields?.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            self.query = q.isEmpty ? nil : q
            self.reload()
        })
        if query != nil { a.addAction(UIAlertAction(title: "clear", style: .destructive) { _ in self.query = nil; self.reload() }) }
        a.addAction(UIAlertAction(title: "cancel", style: .cancel))
        present(a, animated: Theme.shouldAnimate)
    }

    /// The system photo picker: iOS 14 and later hand back only the picture the person chose, with no library
    /// access; below that the older picker is the only one there is.
    @objc private func pictureTapped() {
        let version = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
        guard PictureSend.usesPhotoPicker(majorVersion: version) else {
            let picker = UIImagePickerController()
            picker.sourceType = .photoLibrary
            picker.delegate = self
            present(picker, animated: Theme.shouldAnimate)
            return
        }
        if #available(iOS 14, *) {
            var config = PHPickerConfiguration()
            config.filter = .images
            config.selectionLimit = 1
            let picker = PHPickerViewController(configuration: config)
            picker.delegate = self
            present(picker, animated: Theme.shouldAnimate)
        }
    }

    /// Sends the chosen picture with whatever words are in the composer, the same way the other clients do.
    fileprivate func sendPicture(_ data: Data) {
        guard let core = Core.shared.core else { return }
        let caption = PictureSend.caption(input.text ?? "")
        input.text = ""
        Theme.placeholder(input, "message")
        do {
            _ = try core.sendPicture(chatId: chatId, caption: caption, file: data, replyTo: replyTo)
            replyTo = nil
        } catch {
            let a = UIAlertController(title: "that did not work", message: "\(error)", preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "ok", style: .default))
            present(a, animated: Theme.shouldAnimate)
        }
        reload()
    }

    /// Back on screen: a message that arrived while the app was off screen is unread until the conversation is on
    /// screen again. The core is told it is visible first, here as well as in the app delegate, so this reload cannot
    /// run against a core that still thinks it is off screen whatever order UIKit delivers the two.
    @objc private func becameActive() {
        Core.shared.core?.setVisible(visible: true)
        reload()
    }

    @objc func reload() {
        guard let core = Core.shared.core else { return }
        if let q = query { messages = core.search(query: q, chatId: chatId, limit: 100).reversed() }
        else { messages = core.cached(chatId: chatId, before: nil, limit: 100).reversed() }
        // Read before the table is reloaded: the row count and the scroll both depend on how many are still queued.
        pending = core.outbox(chatId: chatId)
        #if DEBUG
        // What the search returned and what this phone still had to send when it did. A row on screen during a search
        // is either a result or a message the outbox has not delivered yet, and a frame on its own cannot tell the two
        // apart. The queued count is the outbox itself, not what the thread draws: a number that is zero by construction
        // says nothing about where the extra row came from.
        if let q = query { swipeTrace("SEARCH q=\(q) rows=\(messages.count) queued=\(pending.count)") }
        #endif
        waiting = Dictionary(uniqueKeysWithValues: (core.outboxWaiting(chatId: chatId) ?? []).map { ($0.clientId, $0.reason) })
        pendingDeletes = Set(core.pendingDeletes(chatId: chatId))
        #if DEBUG
        if !pendingDeletes.isEmpty { swipeTrace("OUTBOX pendingDeletes=\(pendingDeletes.count)") }
        #endif
        table.reloadData()
        // The last row is the newest queued message when there is one: a message still on its way is the one the person
        // just sent, and scrolling to the last delivered message would leave it below the fold.
        let rows = messages.count + drawnPending.count
        if rows > 0 { table.scrollToRow(at: IndexPath(row: rows - 1, section: 0), at: .bottom, animated: false) }
        core.markRead(chatId: chatId)
        peerRead = core.peerRead(chatId: chatId)
        refreshBlock()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // Back from the details screen: a block made there changes what the composer offers here, and nothing else tells
        // this view about it. Found by the block scene - the composer stayed open to a blocked person until the next
        // message arrived and reloaded the row.
        refreshBlock()
    }

    /// A blocked person cannot reach you, so the composer says why instead of taking words that go nowhere.
    /// Unblocking lives on the details screen, where the switch is.
    private func refreshBlock() {
        guard editId == nil, replyTo == nil else { return }
        guard let chat = Core.shared.core?.state()?.chats.first(where: { $0.id == chatId }), chat.kind == "dm" else { return }
        // A failed ask leaves the composer open: the server refuses a blocked person's messages anyway, and closing the
        // composer on a guess is worse than letting the server be the one to say no.
        let blocked = (try? Core.shared.core?.blocked())?.contains(chat.peer) ?? false
        input.isEnabled = !blocked
        // Same rule for the picture button: a blocked person cannot reach you, so a picture to them goes nowhere.
        pictureButton.isEnabled = PictureSend.canOffer(hasChat: true, blocked: blocked)
        pictureButton.alpha = pictureButton.isEnabled ? 1 : 0.4
        Theme.placeholder(input, blocked ? "you blocked \(chat.peer)" : "message")
    }

    private func header(for chat: FfiChat) -> UIView {
        let title = UILabel()
        title.text = ChatListViewController.title(chat)
        title.textColor = Theme.palette.ink
        title.font = .preferredFont(forTextStyle: .headline)
        let stack = UIStackView(arrangedSubviews: [])
        stack.axis = .horizontal
        stack.spacing = 6
        if let data = Core.shared.core?.avatar(username: chat.peer).flatMap({ UIImage(data: $0.bytes) }) {
            let image = UIImageView(image: data)
            image.layer.cornerRadius = 12
            image.clipsToBounds = true
            image.contentMode = .scaleAspectFill
            image.widthAnchor.constraint(equalToConstant: 24).isActive = true
            image.heightAnchor.constraint(equalToConstant: 24).isActive = true
            stack.addArrangedSubview(image)
        }
        stack.addArrangedSubview(title)
        // The username stays visible beside the name: the name is decoration, the username is the identity.
        if chat.kind == "dm", let n = Core.shared.core?.displayName(username: chat.peer), !n.isEmpty {
            let user = UILabel()
            user.text = chat.peer
            user.textColor = Theme.palette.ink3
            user.font = .preferredFont(forTextStyle: .caption1)
            stack.addArrangedSubview(user)
        }
        return stack
    }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { messages.count + drawnPending.count }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        if indexPath.row >= messages.count { return pendingCell(drawnPending[indexPath.row - messages.count]) }
        let m = messages[indexPath.row]
        let cell = MessageCell()
        let p = Theme.palette
        cell.backgroundColor = p.bg
        // A search result says when it was said as well as who said it: two matching lines with no time leave a
        // person reading every result to find the one they meant. Outside a search the cell keeps just the name.
        cell.author.text = query.map { q in "\(m.author)  \(MessageCell.clock(m.created))" } ?? m.author
        cell.author.textColor = p.ink2
        let core = Core.shared.core
        let picture = m.deleted || m.id <= 0 ? nil : core?.picture(messageId: m.id).flatMap { p in UIImage(data: p.bytes) }
        cell.setPicture(picture)
        cell.onPicture = picture.map { image in { [weak self] in self?.present(ImageViewerViewController(image: image), animated: Theme.shouldAnimate) } }
        if m.deleted {
            // Same words as the web, the desktop and Android: a row that says something different on each client is a
            // row a person has to read twice. A delete still in the outbox says so, because the other devices still
            // show the message until it reaches them.
            if pendingDeletes.contains(m.clientId) {
                let line = NSMutableAttributedString(string: "message deleted", attributes: [
                    .font: cell.body.font as Any, .foregroundColor: p.ink3,
                ])
                let size = (cell.body.font?.pointSize ?? 15) - 2
                line.append(NSAttributedString(string: "  still going out", attributes: [
                    .font: UIFont.systemFont(ofSize: size), .foregroundColor: p.ink2,
                ]))
                cell.body.attributedText = line
            } else {
                // The cell is reused: a plain text set leaves an old attributed line behind.
                cell.body.attributedText = nil
                cell.body.text = "message deleted"
                cell.body.textColor = p.ink3
            }
        } else if picture != nil && m.content == "[image]" {
            // A picture sent without a caption carries only this placeholder text for clients that cannot draw it.
            cell.body.attributedText = nil
        } else {
            let mention = Core.shared.core?.state()?.chats.first(where: { $0.id == chatId && $0.kind == "group" }) != nil ? Core.shared.core?.state()?.username : nil
            let rendered = Markdown.render(m.content, ink: p.ink, dim: p.ink2, accent: p.accent, surface: p.surface2, mentionColor: p.mention, mention: mention)
            // While searching, the word that matched wears the accent: a result that does not say which word it was
            // found by leaves the person hunting for it in their own message.
            cell.body.attributedText = query.map { SearchText.mark(rendered, query: $0, highlight: p.accent.withAlphaComponent(0.35)) } ?? rendered
        }
        let rtl = !m.deleted && isRtl(text: m.content)
        cell.body.textAlignment = rtl ? .right : .left
        cell.author.textAlignment = rtl ? .right : .left
        // A tombstone is bare: what the deleted message was answering is a fact about the message somebody asked
        // to stop existing. The web has always drawn it that way; the other three now do too.
        if !m.deleted, let id = m.replyTo, let q = messages.first(where: { $0.id == id }) {
            cell.showQuote("\(q.author)  \(q.content.split(separator: "\n").first.map(String.init) ?? "")", background: p.surface2, color: p.ink2) { [weak self] in
                guard let self = self, let at = self.messages.firstIndex(where: { $0.id == id }) else { return }
                self.table.scrollToRow(at: IndexPath(row: at, section: 0), at: .top, animated: Theme.shouldAnimate)
            }
        }
        let mine = m.author == Core.shared.core?.state()?.username
        cell.read.textColor = p.ink3
        cell.showRead(mine && (peerRead.map { m.id <= $0 } ?? false))
        cell.selectionStyle = .none
        return cell
    }

    /// A message this phone is still holding: "sending" while it is on its way, and "not sent, tap to try again" when the
    /// server refused it - the same words as Android. Only the second is a control.
    private func pendingCell(_ p: FfiOutboxItem) -> UITableViewCell {
        let pal = Theme.palette
        let cell = MessageCell()
        cell.backgroundColor = pal.bg
        cell.author.text = Core.shared.core?.state()?.username
        cell.author.textColor = pal.ink2
        cell.body.text = p.content
        cell.body.textColor = pal.ink2
        let why = waiting[p.clientId]
        cell.showState(
            PendingRow.state(failed: p.failed, waiting: why, online: Core.shared.core?.isOnline() == true, prep: p.prep),
            color: p.failed ? pal.danger : pal.ink3, wraps: why != nil || p.prep == "unprepared",
        )
        cell.selectionStyle = .none
        return cell
    }

    /// A message that can neither go nor be retried has to be removable. A swipe is the iOS way to take a row away and
    /// it is deliberate enough that a waiting message is not lost to a stray tap.
    func tableView(_ tableView: UITableView, trailingSwipeActionsConfigurationForRowAt indexPath: IndexPath) -> UISwipeActionsConfiguration? {
        guard indexPath.row >= messages.count else { return nil }
        let p = drawnPending[indexPath.row - messages.count]
        let why = waiting[p.clientId]
        let state = PendingRow.state(failed: p.failed, waiting: why, online: Core.shared.core?.isOnline() == true, prep: p.prep)
        let discardable = PendingRow.canDiscard(failed: p.failed, waiting: why, prep: p.prep)
        #if DEBUG
        // The swipe's own record. A refused swipe leaves the screen exactly as it was, so a picture of the row afterwards is a
        // picture of nothing happening - "the state forbids it" and "the gesture never arrived" produce identical pixels. This
        // line is the third fact: the handler ran, on this row, and this is what it decided. The workflow reads it beside the
        // frames and fails the run unless it holds both a discard and a refusal.
        swipeTrace("SWIPE client=\(p.clientId) state=\(state) discard=\(discardable ? "yes" : "no")")
        #endif
        guard discardable else { return nil }
        let discard = UIContextualAction(style: .destructive, title: "discard") { [weak self] _, _, done in
            let ok = Core.shared.core?.discardSend(clientId: p.clientId) ?? false
            if ok { self?.reload() }
            done(ok)
        }
        return UISwipeActionsConfiguration(actions: [discard])
    }

    /// What the core said about a refused message, shown once and dismissed by the person.
    private func showRefusal(_ message: String) {
        let host = navigationController ?? self
        // One at a time: a second refusal while the first is on screen is the same news, and UIKit drops a presentation made
        // from a controller that is not in the window.
        guard host.presentedViewController == nil else { return }
        let a = UIAlertController(title: "not sent", message: message, preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        host.present(a, animated: Theme.shouldAnimate)
    }

    #if DEBUG
    /// Appends a line to the file the workflow copies out beside the frames.
    ///
    /// A simulator app's stdout never reaches the job's log, so a print here would be invisible exactly when it is needed -
    /// the same reason the queue-seal line is written to a file.
    private func swipeTrace(_ line: String) {
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let url = dir.appendingPathComponent("swipe.txt")
        let before = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        try? (before + line + "\n").write(to: url, atomically: true, encoding: .utf8)
    }
    #endif

    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        if indexPath.row >= messages.count {
            let p = drawnPending[indexPath.row - messages.count]
            tableView.deselectRow(at: indexPath, animated: false)
            if PendingRow.isRetry(failed: p.failed, waiting: waiting[p.clientId]), Core.shared.core?.retrySend(clientId: p.clientId) == true { reload() }
            return
        }
        let m = messages[indexPath.row]
        guard !m.deleted else { return }
        guard let cell = tableView.cellForRow(at: indexPath) as? MessageCell else { return }
        let mine = m.author == Core.shared.core?.state()?.username
        var actions: [(String, () -> Void)] = [
            ("reply", { self.replyTo = m.id; Theme.placeholder(self.input, "replying to \(m.author)"); self.input.becomeFirstResponder() }),
            ("copy", { CopiedToast.copy(m.content) }),
        ]
        if mine {
            actions.append(("edit", { self.editId = m.id; self.input.text = m.content; self.input.becomeFirstResponder() }))
            actions.append(("delete", { self.holdDelete(m.id) }))
        }
        if let url = Markdown.firstLink(m.content) { actions.append(("open link", { UIApplication.shared.open(url) })); actions.append(("copy link", { CopiedToast.copy(url.absoluteString) })) }
        tableView.deselectRow(at: indexPath, animated: false)
        cell.showMenu(actions)
    }

    /// Holds the delete for a few seconds so a mistap can be taken back. The core sends nothing until it lands.
    private func holdDelete(_ id: Int64) {
        cancelHeldDelete()
        heldDelete = id
        Theme.placeholder(input, "deleting that message")
        navigationItem.leftBarButtonItem = UIBarButtonItem(title: "undo", style: .plain, target: self, action: #selector(undoDelete))
        heldTimer = Timer.scheduledTimer(withTimeInterval: 5, repeats: false) { [weak self] _ in
            guard let self, self.heldDelete == id else { return }
            #if DEBUG
            // The hold is a timer in the view: a run that ends up red has to say whether it fired at all, and whether the
            // core still has the delete in its outbox afterwards.
            swipeTrace("HELD delete=\(id)")
            #endif
            try? Core.shared.core?.delete(id: id)
            #if DEBUG
            swipeTrace("HELD after delete=\(id) pending=\(Core.shared.core?.pendingDeletes(chatId: chatId).count ?? -1)")
            #endif
            self.clearHeldDelete()
            self.reload()
        }
    }

    @objc private func undoDelete() {
        // Undo stops the delete. It does not take back a message the other person has already read.
        cancelHeldDelete()
    }

    private func cancelHeldDelete() {
        heldTimer?.invalidate()
        heldTimer = nil
        if heldDelete != nil { clearHeldDelete() }
    }

    private func clearHeldDelete() {
        heldDelete = nil
        Theme.placeholder(input, "message")
        navigationItem.leftBarButtonItem = nil
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let text = (textField.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let core = Core.shared.core else { return false }
        // The words are cleared only once the core has taken them. A send or an edit that fails used to clear the field
        // first and swallow the reason, so a message the core refused - text past the limit, an outbox that cannot store
        // the row - was gone with nothing said. Every other client keeps the words and says why; here they at least stay
        // where the person can try again. The sentence still has nowhere to go on this screen: PROGRESS records that.
        let took = Composer.tookDraft {
            if let id = editId { try core.edit(id: id, content: text); editId = nil }
            else { _ = try core.send(chatId: chatId, content: text, replyTo: replyTo) }
        }
        guard took else { return false }
        textField.text = ""
        replyTo = nil
        Theme.placeholder(textField, "message")
        reload()
        return false
    }

    // MARK: - picking a picture

    func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
        picker.dismiss(animated: Theme.shouldAnimate)
        guard let image = info[.originalImage] as? UIImage, let data = image.jpegData(compressionQuality: 0.9) else { return }
        sendPicture(data)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: Theme.shouldAnimate)
    }
}

/// The photo picker is iOS 14 and later, and this app runs on 12: the conformance lives here rather than on the
/// class, so the older versions compile and keep the older picker.
@available(iOS 14, *)
extension ChatViewController: PHPickerViewControllerDelegate {
    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: Theme.shouldAnimate)
        guard let item = results.first?.itemProvider, item.canLoadObject(ofClass: UIImage.self) else { return }
        item.loadObject(ofClass: UIImage.self) { [weak self] object, _ in
            guard let self, let image = object as? UIImage, let data = image.jpegData(compressionQuality: 0.9) else { return }
            // Back on the main thread: the send touches the store and the table.
            DispatchQueue.main.async { self.sendPicture(data) }
        }
    }
}

/// One message: author, an optional quote chip (background only, tap jumps to the original) and the body.
final class MessageCell: UITableViewCell {
    /// The time a message was sent, in the reader's own clock: 24 hour, because the other clients are.
    static func clock(_ seconds: Int64) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_GB")
        f.dateFormat = "HH:mm"
        return f.string(from: Date(timeIntervalSince1970: TimeInterval(seconds)))
    }

    let author = UILabel()
    let body = UILabel()
    let read = UILabel()
    private let picture = UIImageView()
    private let quoteBox = UIView()
    private let quoteLabel = UILabel()
    private var onQuote: (() -> Void)?
    var onPicture: (() -> Void)?

    init() {
        super.init(style: .default, reuseIdentifier: nil)
        author.font = .systemFont(ofSize: 12)
        body.numberOfLines = 0
        quoteLabel.font = .systemFont(ofSize: 12)
        quoteLabel.lineBreakMode = .byTruncatingTail
        quoteLabel.translatesAutoresizingMaskIntoConstraints = false
        quoteBox.layer.cornerRadius = 3
        quoteBox.isHidden = true
        quoteBox.addSubview(quoteLabel)
        quoteBox.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(quoteTapped)))
        NSLayoutConstraint.activate([
            quoteLabel.topAnchor.constraint(equalTo: quoteBox.topAnchor, constant: 2),
            quoteLabel.bottomAnchor.constraint(equalTo: quoteBox.bottomAnchor, constant: -2),
            quoteLabel.leadingAnchor.constraint(equalTo: quoteBox.leadingAnchor, constant: 6),
            quoteLabel.trailingAnchor.constraint(equalTo: quoteBox.trailingAnchor, constant: -6),
        ])
        picture.layer.cornerRadius = 4
        picture.clipsToBounds = true
        picture.contentMode = .scaleAspectFit
        picture.isHidden = true
        picture.isUserInteractionEnabled = true
        picture.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(pictureTapped)))
        let who = UIStackView(arrangedSubviews: [author])
        read.font = .systemFont(ofSize: 11)
        read.text = "read"
        read.isHidden = true
        let stack = UIStackView(arrangedSubviews: [who, quoteBox, picture, body, read])
        stack.axis = .vertical
        stack.alignment = .leading
        stack.spacing = 2
        stack.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 6),
            stack.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -6),
            stack.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -16),
            body.widthAnchor.constraint(equalTo: stack.widthAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// The line under a message that is not a message yet: "sending", or the refusal.
    func showState(_ text: String, color: UIColor, wraps: Bool = false) {
        // A waiting row carries the reason as well as the state, and one line of a phone is not enough for a sentence.
        read.numberOfLines = wraps ? 0 : 1
        read.text = text
        read.textColor = color
        read.isHidden = false
    }

    func showQuote(_ text: String, background: UIColor, color: UIColor, onTap: @escaping () -> Void) {
        quoteLabel.text = text
        quoteLabel.textColor = color
        quoteBox.backgroundColor = background
        quoteBox.isHidden = false
        onQuote = onTap
    }

    /// The picture under the message, at most 240 points wide and 240 tall, in its own proportions.
    func setPicture(_ image: UIImage?) {
        picture.image = image
        picture.isHidden = image == nil
        picture.constraints.forEach { picture.removeConstraint($0) }
        guard let image = image, image.size.width > 0, image.size.height > 0 else { return }
        let scale = min(1, 240 / image.size.width, 240 / image.size.height)
        picture.widthAnchor.constraint(equalToConstant: image.size.width * scale).isActive = true
        picture.heightAnchor.constraint(equalToConstant: image.size.height * scale).isActive = true
    }

    /// The marker under your own message once the other person has read it.
    func showRead(_ on: Bool) { read.isHidden = !on }

    @objc private func quoteTapped() { onQuote?() }
    @objc private func pictureTapped() { onPicture?() }

    /// A small bubble next to the message, the system edit menu, so nothing dims the chat.
    private var menuActions: [String: () -> Void] = [:]
    override var canBecomeFirstResponder: Bool { true }
    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool { menuActions[NSStringFromSelector(action)] != nil }

    func showMenu(_ actions: [(String, () -> Void)]) {
        menuActions = [:]
        var items: [UIMenuItem] = []
        for (title, run) in actions {
            let sel: Selector
            switch title {
            case "reply": sel = #selector(koReply)
            case "copy": sel = #selector(koCopy)
            case "edit": sel = #selector(koEdit)
            case "open link": sel = #selector(koOpen)
            case "copy link": sel = #selector(koCopyLink)
            default: sel = #selector(koDelete)
            }
            menuActions[NSStringFromSelector(sel)] = run
            items.append(UIMenuItem(title: title, action: sel))
        }
        becomeFirstResponder()
        let menu = UIMenuController.shared
        menu.menuItems = items
        menu.setTargetRect(contentView.bounds, in: contentView)
        menu.setMenuVisible(true, animated: Theme.shouldAnimate)
    }

    @objc private func koReply() { menuActions[NSStringFromSelector(#selector(koReply))]?() }
    @objc private func koCopy() { menuActions[NSStringFromSelector(#selector(koCopy))]?() }
    @objc private func koEdit() { menuActions[NSStringFromSelector(#selector(koEdit))]?() }
    @objc private func koCopyLink() { menuActions[NSStringFromSelector(#selector(koCopyLink))]?() }
    @objc private func koOpen() { menuActions[NSStringFromSelector(#selector(koOpen))]?() }
    @objc private func koDelete() { menuActions[NSStringFromSelector(#selector(koDelete))]?() }
}
