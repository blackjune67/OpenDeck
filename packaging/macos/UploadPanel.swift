import AppKit
import UniformTypeIdentifiers
import WebKit

@MainActor
enum UploadPanel {
    // WKOpenPanelParameters omits HTML's accept attribute. A label click can
    // activate a hidden input without making it document.activeElement.
    static func install(in view: WKWebView) {
        let script = WKUserScript(source: """
            document.addEventListener("click", event => {
                const input = event.target;
                if (input instanceof HTMLInputElement && input.type === "file") {
                    globalThis.openDeckUploadAccept = input.accept;
                }
            }, true);
            """, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: .defaultClient)
        view.configuration.userContentController.addUserScript(script)
    }

    static func make(in view: WKWebView, frame: WKFrameInfo, parameters: WKOpenPanelParameters,
                     completion: @escaping (NSOpenPanel?) -> Void) {
        guard frame.isMainFrame else { completion(nil); return }
        let read = """
            (() => {
                const accept = globalThis.openDeckUploadAccept;
                delete globalThis.openDeckUploadAccept;
                return accept;
            })()
            """
        view.evaluateJavaScript(read, in: frame, in: .defaultClient) { result in
            guard case .success(let value) = result, let accept = value as? String else {
                completion(nil)
                return
            }
            let supported: [String: UTType] = [
                "image/gif": .gif, "image/png": .png, "image/jpeg": .jpeg, "image/webp": .webP
            ]
            let types = accept.split(separator: ",").compactMap {
                supported[$0.trimmingCharacters(in: .whitespaces).lowercased()]
            }
            guard !types.isEmpty else { completion(nil); return }
            let panel = NSOpenPanel()
            panel.allowsMultipleSelection = parameters.allowsMultipleSelection
            panel.allowedContentTypes = types
            completion(panel)
        }
    }
}
