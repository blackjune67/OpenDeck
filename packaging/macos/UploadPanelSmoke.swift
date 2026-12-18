import AppKit
import UniformTypeIdentifiers
import WebKit

// Exercise the actual WKWebView callback without opening a sheet or choosing a user file.
@main @MainActor
final class UploadPanelSmoke: NSObject, WKUIDelegate, WKNavigationDelegate {
    private var ready = false
    private var received: [UTType]?

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        ready = true
    }

    func webView(_ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping ([URL]?) -> Void) {
        UploadPanel.make(in: webView, frame: frame, parameters: parameters) { panel in
            self.received = panel?.allowedContentTypes ?? []
            completionHandler(nil)
        }
    }

    static func main() {
        _ = NSApplication.shared
        let delegate = UploadPanelSmoke()
        let view = WKWebView()
        view.uiDelegate = delegate
        view.navigationDelegate = delegate
        UploadPanel.install(in: view)
        view.loadHTMLString("""
            <label id="gif"><input type="file" accept="image/gif" hidden>GIF</label>
            <label id="icon"><input type="file" accept="image/png,image/jpeg,image/webp" hidden>Icon</label>
            """, baseURL: nil)
        func waitFor(_ condition: () -> Bool) {
            let deadline = Date().addingTimeInterval(8)
            while !condition() && Date() < deadline {
                RunLoop.main.run(until: Date().addingTimeInterval(0.02))
            }
            precondition(condition(), "Timed out waiting for WebKit")
        }
        waitFor { delegate.ready }
        let cases: [(String, [UTType])] = [("gif", [.gif]), ("icon", [.png, .jpeg, .webP]), ("gif", [.gif])]
        for (id, expected) in cases {
            delegate.received = nil
            view.evaluateJavaScript("document.getElementById('\(id)').click()")
            waitFor { delegate.received != nil }
            precondition(delegate.received == expected, "Wrong upload filter for \(id)")
        }
        print("WebKit GIF and icon upload filters verified.")
    }
}
