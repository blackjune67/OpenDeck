import WebKit
import AppKit

func label(_ english: String, _ korean: String) -> String {
    Locale.preferredLanguages.first?.hasPrefix("ko") == true ? korean : english
}

/// One retained window keeps drafts and the current tab across close/reopen.
final class SettingsWindow: NSWindow, WKNavigationDelegate, WKUIDelegate {
    private let dashboard: URL
    private let webView = WKWebView()

    init(url: URL, updates: Updates) {
        dashboard = url
        let available = NSScreen.main?.visibleFrame.size ?? NSSize(width: 1180, height: 840)
        let rect = NSRect(x: 0, y: 0, width: min(1180, available.width - 40),
                          height: min(800, available.height - 80))
        super.init(contentRect: rect, styleMask: [.titled, .closable, .miniaturizable, .resizable],
                   backing: .buffered, defer: false)
        title = label("OpenDeck Settings", "OpenDeck 설정")
        isReleasedWhenClosed = false
        contentMinSize = NSSize(width: 720, height: 480)
        center()
        setFrameAutosaveName("OpenDeckSettings")
        contentView = webView
        webView.navigationDelegate = self
        webView.uiDelegate = self
        UploadPanel.install(in: webView)
        updates.attach(to: webView, dashboard: url)
        webView.load(URLRequest(url: dashboard))
    }

    func present() {
        if isMiniaturized { deminiaturize(nil) }
        NSApp.activate()
        makeKeyAndOrderFront(nil)
    }

    // The menu bar app has no standard File or Edit menu to dispatch shortcuts.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let modifiers = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        let key = event.charactersIgnoringModifiers?.lowercased() ?? ""
        if modifiers == .command {
            switch key {
            case "w": performClose(nil); return true
            case "m": performMiniaturize(nil); return true
            case "q": NSApp.terminate(nil); return true
            default: break
            }
            let edit = ["a": "selectAll:", "c": "copy:", "x": "cut:", "v": "paste:", "z": "undo:"]
            if let action = edit[key], NSApp.sendAction(Selector(action), to: nil, from: self) { return true }
        } else if modifiers == [.command, .shift], key == "z" {
            return NSApp.sendAction(Selector(("redo:")), to: nil, from: self)
        }
        return super.performKeyEquivalent(with: event)
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        let url = action.request.url
        let local = url?.scheme == dashboard.scheme && url?.host == dashboard.host && url?.port == dashboard.port
        decisionHandler(local ? .allow : .cancel)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.reload()
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                 withError error: Error) {
        guard (error as NSError).code != NSURLErrorCancelled else { return }
        let dialog = NSAlert()
        dialog.messageText = label("Could not load settings", "설정을 불러오지 못했습니다")
        dialog.informativeText = error.localizedDescription
        dialog.addButton(withTitle: label("Retry", "다시 시도"))
        dialog.addButton(withTitle: label("Close", "닫기"))
        dialog.beginSheetModal(for: self) { [weak self] response in
            guard let self else { return }
            if response == .alertFirstButtonReturn {
                self.webView.load(URLRequest(url: self.dashboard))
            } else {
                self.close()
            }
        }
    }

    func webView(_ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping ([URL]?) -> Void) {
        UploadPanel.make(in: webView, frame: frame, parameters: parameters) { [weak self] panel in
            guard let self, let panel else { completionHandler(nil); return }
            panel.beginSheetModal(for: self) { result in
                completionHandler(result == .OK ? panel.urls : nil)
            }
        }
    }
}
