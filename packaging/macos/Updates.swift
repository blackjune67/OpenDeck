import AppKit
#if SPARKLE
import Sparkle
#endif
import WebKit

/// Sparkle owns scheduling, preferences and installation. Only our settings
/// window can ask for a check or change the two user-facing preferences.
@MainActor
final class Updates: NSObject, WKScriptMessageHandlerWithReply {
    #if SPARKLE
    private var controller: SPUStandardUpdaterController?
    #endif
    private var dashboard: URL?
    private weak var checkItem: NSMenuItem?
    private(set) var hasDraft = false
    private let community = Bundle.main.object(forInfoDictionaryKey: "OpenDeckCommunityBuild") as? Bool == true
    private let title = label("Check for Updates…", "업데이트 확인…")

    func install(in menu: NSMenu) {
        let item = menu.addItem(withTitle: title, action: nil, keyEquivalent: "")
        checkItem = item
        if community {
            item.title = label("Manual updates · DMG or Homebrew", "수동 업데이트 · DMG 또는 Homebrew")
            return
        }
        guard Bundle.main.object(forInfoDictionaryKey: "OpenDeckLocalBuild") as? Bool != true else {
            item.title = label("Updates unavailable in local builds", "로컬 빌드 · 업데이트 비활성화")
            return
        }
        #if SPARKLE
        let driver = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: self)
        controller = driver
        item.action = #selector(SPUStandardUpdaterController.checkForUpdates(_:))
        item.target = driver
        #endif
    }

    func attach(to view: WKWebView, dashboard: URL) {
        self.dashboard = dashboard
        view.configuration.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "openDeckUpdates")
    }

    func userContentController(_ userContentController: WKUserContentController,
                               didReceive message: WKScriptMessage, replyHandler: @escaping (Any?, String?) -> Void) {
        let origin = message.frameInfo.securityOrigin
        guard let dashboard, message.frameInfo.isMainFrame,
              origin.protocol == dashboard.scheme, origin.host == dashboard.host, origin.port == dashboard.port,
              let data = message.body as? [String: Any], let action = data["action"] as? String else {
            replyHandler(nil, "Invalid origin or message")
            return
        }
        let value = data["value"] as? Bool
        if action == "draft" {
            hasDraft = value == true
            replyHandler(true, nil)
            return
        }
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        #if SPARKLE
        var status: [String: Any] = ["version": version]
        let updater = controller?.updater
        switch action {
        case "status": break
        case "check" where updater?.canCheckForUpdates == true:
            controller?.checkForUpdates(nil)
        case "checks" where value != nil && updater != nil:
            if value == false { updater?.automaticallyDownloadsUpdates = false }
            updater?.automaticallyChecksForUpdates = value == true
        case "downloads" where value != nil && updater?.automaticallyChecksForUpdates == true:
            updater?.automaticallyDownloadsUpdates = value == true
        default:
            replyHandler(nil, "Update action unavailable")
            return
        }
        status["enabled"] = updater != nil
        status["checks"] = updater?.automaticallyChecksForUpdates == true
        status["downloads"] = updater?.automaticallyDownloadsUpdates == true
        #else
        guard action == "status" else { replyHandler(nil, "Local build"); return }
        let status: [String: Any] = ["version": version, "enabled": false, "community": community]
        #endif
        replyHandler(status, nil)
    }
}

#if SPARKLE
extension Updates: @MainActor SPUStandardUserDriverDelegate {
    // Menu bar apps can be running for days without a foreground window.
    var supportsGentleScheduledUpdateReminders: Bool { true }

    func standardUserDriverWillHandleShowingUpdate(_ handleShowingUpdate: Bool,
                                                  forUpdate update: SUAppcastItem, state: SPUUserUpdateState) {
        if !state.userInitiated { checkItem?.title = label("Update Available…", "새 업데이트 있음…") }
    }

    func standardUserDriverWillFinishUpdateSession() { checkItem?.title = title }
}
#endif
