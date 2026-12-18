import AppKit

private func label(_ english: String, _ korean: String) -> String {
    Locale.preferredLanguages.first?.hasPrefix("ko") == true ? korean : english
}

@main
final class OpenDeck: NSObject, NSApplicationDelegate {
    private let service = DeckService(home: FileManager.default.homeDirectoryForCurrentUser)
    private var item: NSStatusItem?
    private var failed = false

    static func main() {
        let application = NSApplication.shared
        let delegate = OpenDeck()
        application.delegate = delegate
        withExtendedLifetime(delegate) { application.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let major = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
        guard DeckService.supports(major) else {
            alert(label("OpenDeck requires macOS 26 or 27.", "OpenDeck은 macOS 26과 27에서만 실행할 수 있습니다."))
            NSApp.terminate(nil)
            return
        }
        let status = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item = status
        if let icon = NSImage(systemSymbolName: "rectangle.grid.3x2.fill", accessibilityDescription: "OpenDeck") {
            status.button?.image = icon
        } else {
            status.button?.title = "OpenDeck"
        }
        status.button?.toolTip = "OpenDeck"
        let menu = NSMenu()
        func add(_ title: String, _ action: Selector, _ key: String = "") {
            menu.addItem(withTitle: title, action: action, keyEquivalent: key).target = self
        }
        add(label("Open Dashboard", "대시보드 열기"), #selector(openDashboard), "o")
        add(label("Show Settings Folder", "설정 폴더 보기"), #selector(showFolder))
        menu.addItem(.separator())
        add(label("Quit OpenDeck", "OpenDeck 종료"), #selector(quit), "q")
        status.menu = menu

        service.onReady = { url in NSWorkspace.shared.open(url) }
        service.onFailure = { [weak self] in
            self?.fail(label("OpenDeck stopped. Quit any other copy using the dashboard port, then check config.json and OpenDeck.log.",
                             "OpenDeck이 중단됐습니다. 같은 포트를 쓰는 기존 OpenDeck을 종료하고 config.json과 OpenDeck.log를 확인하세요."))
        }
        do {
            try service.start(helper: Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/opendeck"))
        } catch {
            fail(error.localizedDescription)
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if service.dashboard != nil { openDashboard() }
        return true
    }

    @objc private func openDashboard() {
        if let url = service.dashboard {
            NSWorkspace.shared.open(url)
        } else {
            alert(label("The dashboard is unavailable. Check dashboard_web.enabled and the port in config.json, then restart OpenDeck.",
                        "대시보드를 열 수 없습니다. config.json에서 dashboard_web.enabled와 포트를 확인하고 OpenDeck을 다시 시작하세요."),
                  offerFolder: true)
        }
    }

    @objc private func showFolder() { NSWorkspace.shared.open(service.directory) }
    @objc private func quit() { NSApp.terminate(nil) }

    private func alert(_ message: String, offerFolder: Bool = false) {
        let dialog = NSAlert()
        dialog.messageText = "OpenDeck"
        dialog.informativeText = message
        dialog.addButton(withTitle: label("OK", "확인"))
        if offerFolder { dialog.addButton(withTitle: label("Show Settings Folder", "설정 폴더 보기")) }
        NSApp.activate()
        if dialog.runModal() == .alertSecondButtonReturn { showFolder() }
    }

    private func fail(_ message: String) {
        guard !failed else { return }
        failed = true
        alert(message, offerFolder: true)
        NSApp.terminate(nil)
    }

    func applicationWillTerminate(_ notification: Notification) { service.stop() }
}
