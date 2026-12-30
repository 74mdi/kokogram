import PhotosUI
import UIKit

final class SettingsViewController: UITableViewController, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        title = "settings"
        navigationItem.rightBarButtonItem = UIBarButtonItem(barButtonSystemItem: .done, target: self, action: #selector(close))
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        applyTheme()
        loadPrivacy()
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    @objc private func close() { dismiss(animated: Theme.shouldAnimate) }

    private let accents = KokogramThemes.accents

    /// Sections: 0 theme, 1 accent, 2 notifications, 3 recovery, 4 account, 5 display name, 6 picture, 7 privacy.
    override func numberOfSections(in tableView: UITableView) -> Int { 8 }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
        ["Theme", "Accent color", "Notifications", "Recovery phrase", "Account", "Display name", "Profile picture", "Privacy"][section]
    }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        [KokogramThemes.all.count, accents.count, 2, 2, 1, 1, 2, privacyRows][section]
    }

    /// Three switches once the account has answered; one line while the ask is out; the reason and "try again" when it
    /// failed. The count changes with the state, so a failed ask cannot leave a switch on screen reading a guess.
    private var privacyRows: Int {
        if privacy != nil { return 3 }
        return privacyError == nil ? 1 : 2
    }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? {
        switch section {
        case 1: return "Theme and accent are saved on your account so your other devices follow."
        case 2: return "Alerts only show while kokogram is running. There is no push on iOS yet."
        case 3: return "Only the device that made the phrase can show it. Making a new one stops the old one working. It restores account access, not lost message history."
        case 5: return "Shown to the people you chat with, and your other devices. Up to 32 characters. Leave it empty and they see your username."
        case 6: return "Shown beside your name, and sent to your chats the same way a message is."
        case 7: return "These sync across your devices. Turning them off hides you; you still see people who share theirs."
        default: return nil
        }
    }

    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
        let p = Theme.palette
        cell.backgroundColor = p.surface
        cell.textLabel?.textColor = p.ink
        switch indexPath.section {
        case 0:
            let t = KokogramThemes.all[indexPath.row].name
            cell.textLabel?.text = t
            cell.accessoryType = t == Theme.name ? .checkmark : .none
        case 1:
            let a = accents[indexPath.row]
            cell.textLabel?.text = a.name
            cell.textLabel?.textColor = Theme.color(a.hex)
            cell.accessoryType = (Theme.accentHex ?? "").lowercased() == a.hex ? .checkmark : .none
        case 3:
            cell.textLabel?.text = indexPath.row == 0 ? "show recovery phrase" : "make a new phrase"
        case 4:
            cell.textLabel?.text = "sign out"
            cell.textLabel?.textColor = .systemRed
        case 6:
            // Changing a picture is the common case, so the row says what it will do rather than always "choose".
            let me = Core.shared.core?.state()?.username ?? ""
            let has = !me.isEmpty && Core.shared.core?.avatar(username: me) != nil
            cell.textLabel?.text = indexPath.row == 0 ? (has ? "change picture" : "choose a picture") : "remove"
        case 5:
            let field = UITextField()
            field.text = Core.shared.core?.myDisplayName() ?? ""
            field.placeholder = "your name"
            field.textColor = p.ink
            field.font = .preferredFont(forTextStyle: .body)
            field.autocapitalizationType = .words
            field.returnKeyType = .done
            field.addTarget(self, action: #selector(nameEdited(_:)), for: .editingDidEndOnExit)
            field.addTarget(self, action: #selector(nameEdited(_:)), for: .editingDidEnd)
            field.frame = cell.contentView.bounds.insetBy(dx: 16, dy: 0)
            field.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            cell.contentView.addSubview(field)
            cell.selectionStyle = .none
        case 7:
            cell.selectionStyle = .none
            if let p3 = privacy {
                let sw = UISwitch()
                sw.tag = indexPath.row
                sw.isOn = indexPath.row == 0 ? p3.presence : (indexPath.row == 1 ? p3.readReceipts : p3.typing)
                sw.addTarget(self, action: #selector(flipPrivacy(_:)), for: .valueChanged)
                cell.textLabel?.text = ["Show when I am online", "Send read receipts", "Send typing indicators"][indexPath.row]
                cell.accessoryView = sw
            } else if let err = privacyError {
                cell.textLabel?.numberOfLines = 0
                if indexPath.row == 0 {
                    cell.textLabel?.text = err
                    cell.textLabel?.textColor = p.danger
                } else {
                    cell.textLabel?.text = "try again"
                    cell.textLabel?.textColor = p.accent
                    cell.selectionStyle = .default
                }
            } else {
                cell.textLabel?.text = "asking the server which settings this account has"
                cell.textLabel?.textColor = p.ink3
            }
        default:
            let sw = UISwitch()
            sw.tag = indexPath.row
            sw.isOn = indexPath.row == 0 ? Alerts.enabled : Alerts.hideText
            sw.addTarget(self, action: #selector(flip(_:)), for: .valueChanged)
            cell.textLabel?.text = indexPath.row == 0 ? "Notify me about new messages" : "Hide the text and sender"
            cell.accessoryView = sw
            cell.selectionStyle = .none
        }
        return cell
    }

    // MARK: privacy

    /// What the account says this device sends, as it last answered. Nil while the ask is out or after it failed: the
    /// switches are never drawn from a guess, which is the same rule the other clients follow.
    private var privacy: FfiPrivacy?
    private var privacyError: String?

    private func reloadPrivacy() { tableView.reloadSections(IndexSet(integer: 7), with: .none) }

    /// Asks the account. A failure keeps the surface up and says why in the person's terms, with "try again" under it.
    private func loadPrivacy() {
        privacy = nil
        privacyError = nil
        reloadPrivacy()
        Core.shared.ask({ try $0.settingsGet() }, done: { [weak self] answer, failure in
            guard let self else { return }
            if let failure = failure {
                self.privacyError = "could not ask the server which settings this account has: " + self.why(failure)
            } else {
                self.privacy = answer
            }
            self.reloadPrivacy()
        })
    }

    /// The switch moves first, and moves back if the account did not take it: a switch that stays where the person put
    /// it while the server refused would tell them something untrue about what their other devices send.
    @objc private func flipPrivacy(_ s: UISwitch) {
        guard let before = privacy else { return }
        var next = before
        if s.tag == 0 { next.presence = s.isOn } else if s.tag == 1 { next.readReceipts = s.isOn } else { next.typing = s.isOn }
        privacy = next
        privacyError = nil
        reloadPrivacy()
        Core.shared.run({ try $0.settingsSet(presence: next.presence, readReceipts: next.readReceipts, typing: next.typing) }, done: { [weak self] failure in
            guard let self, let failure = failure else { return }
            self.privacy = before
            self.privacyError = "these settings did not change: " + self.why(failure)
            self.reloadPrivacy()
        })
    }

    /// The core's own reason, in the words it already wrote for the person, rather than Swift's wrapper text.
    private func why(_ e: Error) -> String {
        switch e {
        case let FfiError.Invalid(reason): return reason
        case let FfiError.Network(reason): return reason
        case let FfiError.Auth(reason): return reason
        case let FfiError.Server(reason): return reason
        case FfiError.NotSignedIn: return "this device is not signed in"
        case let FfiError.Internal(reason): return reason
        default: return (e as NSError).localizedDescription
        }
    }

    /// Saves the name in the field, or clears it when the field is empty.
    @objc private func nameEdited(_ f: UITextField) {
        let name = (f.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        Core.shared.run({ try $0.setDisplayName(name: name) }, done: { [weak self] err in
            guard let err = err else { return }
            let a = UIAlertController(title: "could not save the name", message: err.localizedDescription, preferredStyle: .alert)
            a.addAction(UIAlertAction(title: "ok", style: .default))
            self?.present(a, animated: Theme.shouldAnimate)
        })
    }

    @objc private func flip(_ s: UISwitch) {
        if s.tag == 0 { Alerts.enabled = s.isOn; if s.isOn { Alerts.ask() } } else { Alerts.hideText = s.isOn }
    }

    /// The refusal is a sentence, not a label, so that row is measured rather than cut at forty points.
    override func tableView(_ tableView: UITableView, heightForRowAt indexPath: IndexPath) -> CGFloat {
        if indexPath.section == 7 && privacy == nil { return UITableView.automaticDimension }
        return tableView.rowHeight
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        if indexPath.section == 7 {
            tableView.deselectRow(at: indexPath, animated: false)
            if privacyError != nil && indexPath.row == 1 { loadPrivacy() }
            return
        }
        if indexPath.section <= 1 {
            var theme = Theme.name
            var accent = Theme.accentHex
            if indexPath.section == 0 { theme = KokogramThemes.all[indexPath.row].name } else { accent = accents[indexPath.row].hex }
            Theme.set(theme: theme, accent: accent)
            let t = theme, a = accent ?? ""
            Core.shared.run({ c in
                let cur = c.appearanceGet()
                try c.appearanceSet(theme: t, shape: cur?.shape ?? "rounded", accent: a)
            }, done: { _ in })
            return
        }
        if indexPath.section == 6 {
            if indexPath.row == 1 {
                Core.shared.run({ c in try c.setAvatar(file: nil) }, done: { _ in self.tableView.reloadData() })
                return
            }
            let version = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
            if #available(iOS 14, *), PictureSend.usesPhotoPicker(majorVersion: version) {
                var config = PHPickerConfiguration()
                config.filter = .images
                config.selectionLimit = 1
                let picker = PHPickerViewController(configuration: config)
                picker.delegate = self
                present(picker, animated: Theme.shouldAnimate)
            } else {
                let picker = UIImagePickerController()
                picker.sourceType = .photoLibrary
                picker.delegate = self
                present(picker, animated: Theme.shouldAnimate)
            }
            return
        }
        if indexPath.section == 3 {
            if indexPath.row == 0 {
                if Core.shared.core?.recoveryPhrase() != nil {
                    let vc = RecoveryViewController(); vc.gate = false
                    navigationController?.pushViewController(vc, animated: Theme.shouldAnimate)
                } else {
                    let alert = UIAlertController(title: "No phrase on this device", message: "Use the device that made it, or make a new one here with your password.", preferredStyle: .alert)
                    alert.addAction(UIAlertAction(title: "OK", style: .default)); present(alert, animated: Theme.shouldAnimate)
                }
            } else {
                let alert = UIAlertController(title: "New recovery phrase", message: "This stops your old phrase working. Type your password to confirm.", preferredStyle: .alert)
                alert.addTextField { $0.isSecureTextEntry = true; $0.placeholder = "Current password" }
                alert.addAction(UIAlertAction(title: "Cancel", style: .cancel))
                alert.addAction(UIAlertAction(title: "Make phrase", style: .default) { [weak self, weak alert] _ in
                    let pw = alert?.textFields?.first?.text ?? ""
                    Core.shared.run({ _ = try $0.newRecoveryPhrase(password: pw) }) { err in
                        if let err = err {
                            let a = UIAlertController(title: "Could not make phrase", message: String(describing: err), preferredStyle: .alert)
                            a.addAction(UIAlertAction(title: "OK", style: .default)); self?.present(a, animated: Theme.shouldAnimate)
                        } else {
                            let vc = RecoveryViewController(); vc.gate = false
                            self?.navigationController?.pushViewController(vc, animated: Theme.shouldAnimate)
                        }
                    }
                })
                present(alert, animated: Theme.shouldAnimate)
            }
            return
        }
        guard indexPath.section == 4 else { return }
        Core.shared.run({ try $0.signOut() }) { [weak self] _ in
            self?.dismiss(animated: Theme.shouldAnimate) {
                UIApplication.shared.keyWindow?.rootViewController = UINavigationController(rootViewController: LoginViewController())
            }
        }
    }

    /// Saves the chosen picture as the profile picture, sealed to every chat the same way a message is.
    fileprivate func setAvatar(_ data: Data) {
        Core.shared.run({ c in try c.setAvatar(file: data) }, done: { _ in self.tableView.reloadData() })
    }

    func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
        picker.dismiss(animated: Theme.shouldAnimate)
        guard let image = info[.originalImage] as? UIImage, let data = image.jpegData(compressionQuality: 0.9) else { return }
        setAvatar(data)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { picker.dismiss(animated: Theme.shouldAnimate) }
}

@available(iOS 14, *)
extension SettingsViewController: PHPickerViewControllerDelegate {
    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: Theme.shouldAnimate)
        guard let item = results.first?.itemProvider, item.canLoadObject(ofClass: UIImage.self) else { return }
        item.loadObject(ofClass: UIImage.self) { [weak self] object, _ in
            guard let self, let image = object as? UIImage, let data = image.jpegData(compressionQuality: 0.9) else { return }
            DispatchQueue.main.async { self.setAvatar(data) }
        }
    }
}
