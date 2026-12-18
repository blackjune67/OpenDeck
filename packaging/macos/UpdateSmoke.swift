// Test-only app. Only the disposable bundle can install from the loopback feed.
import AppKit
import Sparkle
import WebKit

@main @MainActor
final class UpdateSmoke: NSObject, SPUUpdaterDelegate {
    private var ready = false
    private var found = false

    func updater(_ updater: SPUUpdater, willInstallUpdateOnQuit item: SUAppcastItem,
                 immediateInstallationBlock: @escaping () -> Void) -> Bool {
        ready = item.versionString == "118"
        return false
    }

    func updater(_ updater: SPUUpdater, didAbortWithError error: Error) {
        print("Update error:", error as NSError)
    }

    private func installOnQuit() {
        let driver = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: self, userDriverDelegate: nil)
        driver.updater.automaticallyChecksForUpdates = true
        driver.updater.automaticallyDownloadsUpdates = true
        driver.startUpdater()
        driver.updater.checkForUpdatesInBackground()
        let deadline = Date().addingTimeInterval(35)
        while !ready && Date() < deadline { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) }
        guard ready else { print("No update scheduled for installation"); exit(1) }
        NSApp.terminate(nil)
    }

    @objc private func foundUpdate(_ note: Notification) {
        let item = note.userInfo?[SUUpdaterAppcastItemNotificationKey] as? SUAppcastItem
        found = item?.versionString == "118" && item?.displayVersionString == "0.2.1"
    }

    static func main() {
        guard Bundle.main.bundleIdentifier?.hasPrefix("com.github.blackjune67.OpenDeck.Test.") == true,
              let feed = Bundle.main.object(forInfoDictionaryKey: "SUFeedURL") as? String,
              let base = URL(string: feed), base.host == "127.0.0.1" else { exit(1) }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let delegate = UpdateSmoke()
        if CommandLine.arguments.contains("--install") {
            delegate.installOnQuit()
            return
        }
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
        updates.attach(to: view, dashboard: base)
        view.load(URLRequest(url: base.deletingLastPathComponent().appendingPathComponent("test.html")))
        while !updates.hasDraft && Date() < deadline { tick() }
        guard updates.hasDraft else { print("Window bridge failed"); exit(1) }
        print("Settings bridge and unsaved draft reporting verified.")
    }
}
