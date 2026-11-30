import UIKit

final class SettingsViewController: UITableViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        tableView.rowHeight = 40
        title = "settings"
        navigationItem.rightBarButtonItem = UIBarButtonItem(barButtonSystemItem: .done, target: self, action: #selector(close))
        NotificationCenter.default.addObserver(self, selector: #selector(applyTheme), name: Theme.changed, object: nil)
        applyTheme()
    }

    @objc private func applyTheme() {
        tableView.backgroundColor = Theme.palette.bg
        tableView.separatorColor = Theme.palette.line
        Theme.style(navigationController)
        tableView.reloadData()
    }

    @objc private func close() { dismiss(animated: true) }

    private let accents = KokogramThemes.accents

    /// Sections: 0 theme, 1 accent, 2 notifications, 3 account.
    override func numberOfSections(in tableView: UITableView) -> Int { 4 }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
        ["Theme", "Accent color", "Notifications", "Account"][section]
    }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        [KokogramThemes.all.count, accents.count, 2, 1][section]
    }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? {
        switch section {
        case 1: return "Theme and accent are saved on your account so your other devices follow."
        case 2: return "Alerts only show while kokogram is running. There is no push on iOS yet."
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
            cell.textLabel?.text = "sign out"
            cell.textLabel?.textColor = .systemRed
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

    @objc private func flip(_ s: UISwitch) {
        if s.tag == 0 { Alerts.enabled = s.isOn; if s.isOn { Alerts.ask() } } else { Alerts.hideText = s.isOn }
    }

    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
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
        guard indexPath.section == 3 else { return }
        Core.shared.run({ try $0.signOut() }) { [weak self] _ in
            self?.dismiss(animated: true) {
                UIApplication.shared.keyWindow?.rootViewController = UINavigationController(rootViewController: LoginViewController())
            }
        }
    }
}
