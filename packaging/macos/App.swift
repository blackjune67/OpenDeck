import AppKit

@main @MainActor
final class OpenDeck: NSObject, NSApplicationDelegate {
    private let service = DeckService(home: FileManager.default.homeDirectoryForCurrentUser)
    private var item: NSStatusItem?
    private var settings: SettingsWindow?
    private let updates = Updates()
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
        add(label("Settings…", "설정…"), #selector(openSettings), ",")
        updates.install(in: menu)
        add(label("About OpenDeck", "OpenDeck 정보"), #selector(about))
        add(label("Show Settings File and Log", "설정 파일 및 로그 보기"), #selector(showFolder))
        menu.addItem(.separator())
        add(label("Quit OpenDeck", "OpenDeck 종료"), #selector(quit), "q")
        status.menu = menu

        service.onReady = { [weak self] _ in self?.openSettings() }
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
        if service.dashboard != nil { openSettings() }
        return true
    }

    @objc private func openSettings() {
        if let url = service.dashboard {
            if settings == nil { settings = SettingsWindow(url: service.initialWindowURL(url), updates: updates) }
            settings?.present()
        } else {
            alert(label("The dashboard is unavailable. Check dashboard_web.enabled and the port in config.json, then restart OpenDeck.",
                        "대시보드를 열 수 없습니다. config.json에서 dashboard_web.enabled와 포트를 확인하고 OpenDeck을 다시 시작하세요."),
                  offerFolder: true)
        }
    }

    @objc private func showFolder() { NSWorkspace.shared.open(service.directory) }
    @objc private func about() {
        NSApp.activate()
        let style = NSMutableParagraphStyle()
        style.alignment = .center
        let credits = NSAttributedString(
            string: label("Developed by @blackjune67", "개발  @blackjune67") + "\n" +
                    label("Based on AgentDeck by @jakeparkcolde", "원작  AgentDeck · @jakeparkcolde"),
            attributes: [.font: NSFont.systemFont(ofSize: 12), .paragraphStyle: style,
                         .foregroundColor: NSColor.labelColor])
        NSApp.orderFrontStandardAboutPanel(options: [.credits: credits])
    }
    @objc private func quit() { NSApp.terminate(nil) }

    private func alert(_ message: String, offerFolder: Bool = false) {
        let dialog = NSAlert()
        dialog.messageText = "OpenDeck"
        dialog.informativeText = message
        dialog.addButton(withTitle: label("OK", "확인"))
        if offerFolder { dialog.addButton(withTitle: label("Show Settings File and Log", "설정 파일 및 로그 보기")) }
        NSApp.activate()
        if dialog.runModal() == .alertSecondButtonReturn { showFolder() }
    }

    private func fail(_ message: String) {
        guard !failed else { return }
        failed = true
        alert(message, offerFolder: true)
        NSApp.terminate(nil)
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard !failed, updates.hasDraft else { return .terminateNow }
        settings?.present()
        let dialog = NSAlert()
        dialog.messageText = label("Discard unsaved changes?", "저장하지 않은 변경 사항을 버릴까요?")
        dialog.addButton(withTitle: label("Keep Editing", "계속 편집"))
        dialog.addButton(withTitle: label("Discard and Quit", "버리고 종료"))
        return dialog.runModal() == .alertSecondButtonReturn ? .terminateNow : .terminateCancel
    }

    func applicationWillTerminate(_ notification: Notification) { service.stop() }
}
