import Foundation

/// The Rust process owns the device, settings and web server. The menu bar
/// only presents the settings window once that process has reported a successful bind.
final class DeckService {
    static func supports(_ major: Int) -> Bool { major == 26 || major == 27 }

    static func dashboardURL(_ line: String) -> URL? {
        let prefix = "dashboard: http://127.0.0.1:"
        guard line.hasPrefix(prefix), line.hasSuffix("/"),
              let port = UInt16(line.dropFirst(prefix.count).dropLast()), port > 0
        else { return nil }
        return URL(string: "http://127.0.0.1:\(port)/")
    }

    let home: URL
    let directory: URL
    var config: URL { directory.appendingPathComponent("config.json") }
    var log: URL { directory.appendingPathComponent("OpenDeck.log") }
    private let process = Process()
    private let output = Pipe()
    private var buffer = Data()
    private var stopping = false
    private(set) var dashboard: URL?
    var onReady: ((URL) -> Void)?
    var onFailure: (() -> Void)?

    init(home: URL) {
        self.home = home
        directory = home.appendingPathComponent("Library/Application Support/OpenDeck", isDirectory: true)
    }

    // Keep a pending first launch across failed binds. Existing installations already
    // have a config and must not see the introduction as part of an update.
    private var pendingIntro: URL { directory.appendingPathComponent(".permission-intro-pending") }

    func prepareConfiguration() throws {
        let files = FileManager.default
        try files.createDirectory(at: directory, withIntermediateDirectories: true,
                                  attributes: [.posixPermissions: 0o700])
        // An empty config uses OpenDeck's own defaults, without example SSH hosts.
        if !files.fileExists(atPath: config.path) {
            try Data().write(to: pendingIntro, options: .atomic)
            try Data("{}\n".utf8).write(to: config, options: .withoutOverwriting)
        }
    }

    func initialWindowURL(_ url: URL) -> URL {
        guard FileManager.default.fileExists(atPath: pendingIntro.path) else { return url }
        try? FileManager.default.removeItem(at: pendingIntro)
        return url.appending(queryItems: [URLQueryItem(name: "firstLaunch", value: "1")])
    }

    func start(helper: URL) throws {
        try prepareConfiguration()
        var env = ProcessInfo.processInfo.environment
        env["OPENDECK_REQUIRE_DASHBOARD"] = "1"
        env["HOME"] = home.path
        let paths = [env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin",
                     "/opt/homebrew/bin", "/usr/local/bin", home.path + "/.local/bin", home.path + "/.cargo/bin"]
        env["PATH"] = paths.joined(separator: ":")
        process.environment = env
        process.currentDirectoryURL = directory
        process.executableURL = helper
        process.arguments = ["--config", config.path]
        process.standardInput = FileHandle.nullDevice
        process.standardOutput = output
        // Keep only the current launch's diagnostics.
        try Data().write(to: log, options: .atomic)
        process.standardError = try FileHandle(forWritingTo: log)
        output.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            if data.isEmpty { handle.readabilityHandler = nil; return }
            DispatchQueue.main.async { self?.receive(data) }
        }
        process.terminationHandler = { [weak self] _ in
            DispatchQueue.main.async {
                guard let self, !self.stopping else { return }
                self.onFailure?()
            }
        }
        try process.run()
    }

    private func receive(_ data: Data) {
        guard !stopping, dashboard == nil, process.isRunning else { return }
        buffer.append(data)
        while let end = buffer.firstIndex(of: 10) {
            let line = String(decoding: buffer[..<end], as: UTF8.self)
            buffer.removeSubrange(...end)
            if let url = Self.dashboardURL(line) {
                dashboard = url
                onReady?(url)
                return
            }
        }
    }

    func stop() {
        stopping = true
        output.fileHandleForReading.readabilityHandler = nil
        if process.isRunning {
            process.terminate()
            process.waitUntilExit()
        }
    }
}
