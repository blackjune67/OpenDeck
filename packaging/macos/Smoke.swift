// Compile with Service.swift. Never open a real deck, browser or user profile.
import Foundation

@main
struct Smoke {
    static func main() throws {
        precondition([25, 26, 27, 28].map(DeckService.supports) == [false, true, true, false])
        for line in ["http://127.0.0.1:8765/", "dashboard: http://localhost:8765/",
                     "dashboard: http://127.0.0.1:0/", "dashboard: http://127.0.0.1:8765/other/"] {
            precondition(DeckService.dashboardURL(line) == nil)
        }
        let helper = URL(fileURLWithPath: CommandLine.arguments[1])
        let home = URL(fileURLWithPath: ProcessInfo.processInfo.environment["HOME"]!)
        let snapshot = try Data(contentsOf: home.appendingPathComponent("snapshot.json"))
        let screen = try JSONSerialization.jsonObject(with: snapshot) as! [String: Any]
        precondition((screen["keys"] as? [Any])?.count == 14)
        let service = DeckService(home: home)
        let fresh = DeckService(home: home.appendingPathComponent("fresh"))
        let base = URL(string: "http://127.0.0.1:8765/")!
        try fresh.prepareConfiguration()
        // A startup failure before the first window must not lose the introduction.
        let retry = DeckService(home: fresh.home)
        try retry.prepareConfiguration()
        precondition(retry.initialWindowURL(base).query == "firstLaunch=1")
        precondition(retry.initialWindowURL(base) == base)
        let next = DeckService(home: fresh.home)
        try next.prepareConfiguration()
        precondition(next.initialWindowURL(base) == base)
        let config = Data("""
        {"dashboard_web":{"port":0},"device":{"vid":65535,"pid":65535},"codex":{"enabled":false}}
        """.utf8)
        try FileManager.default.createDirectory(at: service.directory, withIntermediateDirectories: true)
        try config.write(to: service.config, options: .withoutOverwriting)
        try service.start(helper: helper)
        defer { service.stop() }
        let deadline = Date().addingTimeInterval(10)
        while service.dashboard == nil && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        guard let url = service.dashboard else {
            throw NSError(domain: "No dashboard URL", code: 1)
        }
        precondition(service.initialWindowURL(url) == url)
        print("First launch, retry, relaunch and existing install verified")
        let html = try String(contentsOf: url, encoding: .utf8)
        precondition(html.contains("assets/index.js"))
        let configAfter = try JSONSerialization.jsonObject(with: Data(contentsOf: service.config)) as! [String: Any]
        precondition((configAfter["device"] as? [String: Int])?["vid"] == 65535)
        let state = try JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("api/deck"))) as! [String: Any]
        precondition((state["live"] as? [String: Any])?["connected"] as? Bool == false)
        let profiles = configAfter["profiles"] as! [String: Any]
        let starter = (profiles["items"] as! [[String: Any]])[0]
        precondition(profiles["active"] as? String == "A" && starter["id"] as? String == "A")
        precondition(starter["name"] as? String == "기본프로필")
        precondition(starter["home_pages"] as? [[String]] == [["summary", "machines", "stocks", "", "", "", "", "", "", ""]])
        for bindings in [starter["assignments"], starter["physical"], configAfter["input_actions"], state["global_assignments"]] {
            precondition((bindings as? [String: Any])?.isEmpty == true)
        }
        print("Starter home and unassigned physical inputs verified")
        // A second app must not open the first one's dashboard or claim USB.
        let other = DeckService(home: home.appendingPathComponent("other"))
        try FileManager.default.createDirectory(at: other.directory, withIntermediateDirectories: true)
        let busy = String(decoding: config, as: UTF8.self)
            .replacingOccurrences(of: #""port":0"#, with: #""port":"# + String(url.port!))
        try Data(busy.utf8).write(to: other.config)
        var refused = false
        other.onFailure = { refused = true }
        try other.start(helper: helper)
        defer { other.stop() }
        let limit = Date().addingTimeInterval(5)
        while !refused && Date() < limit {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        let diagnostic = try String(contentsOf: other.log, encoding: .utf8)
        precondition(refused && other.dashboard == nil && diagnostic.contains("dashboard failed to start"))
        print("Occupied port refused without opening the other dashboard")
        print("Dashboard ready on local port \(url.port!), device disconnected, custom settings preserved")
    }
}
