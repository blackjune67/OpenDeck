// Test-only app. It queries a loopback feed and never installs an update.
import AppKit
import Sparkle
import WebKit

@main @MainActor
final class UpdateSmoke: NSObject {
    private var found = false

    @objc private func foundUpdate(_ note: Notification) {
        let item = note.userInfo?[SUUpdaterAppcastItemNotificationKey] as? SUAppcastItem
        found = item?.versionString == "118" && item?.displayVersionString == "0.2.1"
    }

    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let delegate = UpdateSmoke()
        let updates = Updates()
        let menu = NSMenu()
        updates.install(in: menu)
        guard let driver = menu.items.first?.target as? SPUStandardUpdaterController else { exit(1) }
        NotificationCenter.default.addObserver(delegate, selector: #selector(foundUpdate(_:)),
                                               name: .SUUpdaterDidFindValidUpdate, object: nil)
        let deadline = Date().addingTimeInterval(15)
        func tick() { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) }
        while !driver.updater.canCheckForUpdates && Date() < deadline { tick() }
        driver.updater.checkForUpdateInformation()
        while !delegate.found && Date() < deadline { tick() }
        guard delegate.found else { print("No signed test update detected"); exit(1) }
        print("Sparkle discovered 0.2.1 from 0.2.0 without installing it.")
        let view = WKWebView()
        let base = URL(string: Bundle.main.object(forInfoDictionaryKey: "SUFeedURL") as! String)!
        updates.attach(to: view, dashboard: base)
        view.load(URLRequest(url: base.deletingLastPathComponent().appendingPathComponent("test.html")))
        while !updates.hasDraft && Date() < deadline { tick() }
        guard updates.hasDraft else { print("Window bridge failed"); exit(1) }
        print("Settings bridge and unsaved draft reporting verified.")
    }
}
