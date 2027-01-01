import AppKit
import CryptoKit
import Foundation

/// One pass: messages, then contacts, then files. Everything can stop at any point and start again later.
@MainActor
final class Engine: ObservableObject {
    enum Phase: Equatable { case idle, messages, contacts, files(Int, Int) }

    @Published var saved = Store.load()
    @Published var phase = Phase.idle
    @Published var trouble: String?
    /// A newer version of the app, when the server has one.
    @Published var update: String?
    @Published var installing = false
    /// The new version could not be put in place: it has to be done by hand.
    @Published var byHand = !Update.possible
    @Published var automatic = UserDefaults.standard.object(forKey: "automaticUpdates") as? Bool ?? true {
        didSet { UserDefaults.standard.set(automatic, forKey: "automaticUpdates") }
    }
    var announce: ((String) -> Void)?
    /// Is someone looking at the window? Without an answer, as on the command line, nothing is installed alone.
    var watched: (() -> Bool)?
    @Published var canReadMessages = Messages.allowed
    @Published var canReadContacts = People.allowed
    private var stamp = "", lastFull = Date.distantPast, lastLook = Date.distantPast
    private var unreadable: Set<String> = []
    private var task: Task<Void, Never>?
    private var lastPeople = Date.distantPast, lastStart = Date.distantPast
    private var watch: Watch?
    private var waiting: Task<Void, Never>?

    var ready: Bool { saved != nil && canReadMessages }

    func look() {
        let m = Messages.allowed, c = People.allowed
        if m != canReadMessages { canReadMessages = m }
        if c != canReadContacts { canReadContacts = c }
    }

    func connect(_ address: String, _ code: String, _ headers: [Store.Header]) async throws {
        let s = try await Server.pair(address: address, code: code, headers: headers)
        saved = Store.Saved(url: s.url, token: s.token, headers: s.headers)
        Store.save(saved)
        start(everything: true)
    }

    /// A new address or new headers, tried before they replace the old ones. The Mac stays paired.
    func change(_ address: String, _ headers: [Store.Header]) async throws {
        guard let old = saved else { return }
        let server = Server(url: try Server.address(address), token: old.token, headers: try Server.clean(headers))
        try await server.check()
        task?.cancel()
        await task?.value
        remember {
            $0.url = server.url
            $0.headers = server.headers
        }
        start(everything: true)
    }

    nonisolated static let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
    /// Only digits and dots count as a version.
    nonisolated static func newer(_ v: String, than mine: String = version) -> Bool {
        !v.isEmpty && v.count < 20 && v.allSatisfy { $0.isASCII && $0.isNumber || $0 == "." } && v.compare(mine, options: .numeric) == .orderedDescending
    }

    /// Asked by someone: installs the new version, or opens the page to download it.
    func getUpdate() {
        guard let s = saved, !installing else { return }
        guard !byHand else { NSWorkspace.shared.open(s.url.appendingPathComponent("app")); return }
        Task {
            let window = watched?() ?? false
            task?.cancel()
            await task?.value
            await install(window: window)
        }
    }

    private func install(window: Bool) async {
        guard let s = saved, !installing else { return }
        installing = true
        defer { installing = false }
        do {
            try await Update.install(from: Server(s))
            try await Update.restart(window: window)
        } catch {
            NSLog("update: %@", String(describing: error))
            byHand = true
        }
    }

    /// Used from the command line: the app is replaced, not opened.
    func installOnly() async throws {
        guard let s = saved else { throw Trouble.unpaired }
        try await Update.install(from: Server(s))
    }

    func disconnect() {
        task?.cancel()
        saved = nil
        trouble = nil
        update = nil
        lastLook = .distantPast
        stamp = ""
        Store.save(nil)
    }

    /// From now on, a new message starts a pass by itself. Called again once the permission is there.
    func listen() {
        guard watch == nil, ready else { return }
        watch = Watch { [weak self] in MainActor.assumeIsolated { self?.soon() } }
    }

    /// A moment later, to take several changes together, and never more than once every eight seconds.
    private func soon() {
        guard waiting == nil else { return }
        let pause = max(1, 8 - Date().timeIntervalSince(lastStart))
        waiting = Task {
            try? await Task.sleep(for: .seconds(pause))
            // a long sending is under way: this change goes right after it
            await task?.value
            waiting = nil
            start()
        }
    }

    func start(everything: Bool = false) {
        look()
        guard ready, task == nil else { return }
        lastStart = Date()
        if everything {
            stamp = ""
            lastPeople = .distantPast
        }
        task = Task {
            let awake = ProcessInfo.processInfo.beginActivity(options: .userInitiatedAllowingIdleSystemSleep, reason: "Sending messages")
            defer {
                ProcessInfo.processInfo.endActivity(awake)
                task = nil
                phase = .idle
            }
            do {
                try await pass()
                trouble = nil
            } catch is CancellationError {
            } catch {
                trouble = (error as? Trouble)?.text ?? error.localizedDescription
            }
        }
    }

    /// Runs one pass and waits for it. Used from the command line.
    func once() async -> String? {
        start(everything: true)
        await task?.value
        return trouble
    }

    private func remember(_ change: (inout Store.Saved) -> Void) {
        guard var s = saved else { return }
        change(&s)
        saved = s
        Store.save(s)
    }

    private func pass() async throws {
        guard let s = saved else { return }
        let server = Server(s)

        // only our own server is asked, never another site
        if Date().timeIntervalSince(lastLook) > 6 * 3600 {
            let theirs = try await server.hello()
            lastLook = Date()
            update = theirs.flatMap { Self.newer($0) ? $0 : nil }
            byHand = !Update.possible
        }
        if let v = update {
            if automatic, !byHand, watched?() == false { await install(window: false) }
            if byHand || !automatic, let announce, v != saved?.told {
                announce(v)
                remember { $0.told = v }
            }
        }
        let now = Messages.stamp
        if now != stamp || Date().timeIntervalSince(lastFull) > 3600 {
            phase = .messages
            let (copy, m) = try await Task.detached { let c = try Messages.snapshot(); return (c, try Messages.manifest(of: c)) }.value
            defer { try? FileManager.default.removeItem(at: copy) }
            if m.name != s.sent {
                try await send(copy, m, server)
                remember { $0.sent = m.name }
            }
            stamp = now
            lastFull = Date()
        }
        if canReadContacts, Date().timeIntervalSince(lastPeople) > 240 {
            phase = .contacts
            let people = try await Task.detached { try People.all() }.value
            let encoder = JSONEncoder()
            encoder.outputFormatting = .sortedKeys
            let name = hex(SHA256.hash(data: try encoder.encode(people)))
            if name != saved?.contacts {
                try await server.call("POST", "/api/sync/contacts", json: people)
                remember { $0.contacts = name }
            }
            lastPeople = Date()
        }
        try await files(server)
        try Task.checkCancellation()
        remember { $0.last = Date() }
    }

    private func send(_ copy: URL, _ m: Messages.Manifest, _ server: Server) async throws {
        struct Answer: Decodable { let missing: [String] }
        let missing = Set(try JSONDecoder().decode(Answer.self, from: try await server.call("POST", "/api/sync/manifest", json: m)).missing)
        let h = try FileHandle(forReadingFrom: copy)
        defer { try? h.close() }
        var done: Set<String> = []
        for (i, b) in m.blocks.enumerated() where missing.contains(b) && done.insert(b).inserted {
            try Task.checkCancellation()
            try h.seek(toOffset: UInt64(i * Messages.block))
            guard let d = try h.read(upToCount: Messages.block) else { throw Trouble.database }
            try await server.put("/api/sync/blocks/\(b)", d)
        }
        try await server.call("POST", "/api/sync/commit", json: m)
    }

    private func files(_ server: Server) async throws {
        struct File: Decodable, Sendable { let id, path: String; let mime: String? }
        struct Answer: Decodable { let files: [File] }
        let all = try JSONDecoder().decode(Answer.self, from: try await server.get("/api/sync/files")).files
        // photos left in iCloud, or outside the Messages folder, have nothing to send
        let list = all.filter { !unreadable.contains($0.id) }.compactMap { f in Messages.file(f.path).map { (f, $0) } }
        guard !list.isEmpty else { return }
        phase = .files(0, list.count)
        var next = list.makeIterator(), done = 0
        try await withThrowingTaskGroup(of: String?.self) { group in
            func add() {
                guard let (f, url) = next.next() else { return }
                group.addTask {
                    try Task.checkCancellation()
                    let p = await Preview.make(for: url, mime: f.mime)
                    do {
                        if let d = p.data { try await server.put("/api/sync/files/\(f.id)/preview", d, type: p.type, headers: p.headers) }
                        try await server.put("/api/sync/files/\(f.id)/original", file: url, type: f.mime ?? p.original ?? "application/octet-stream", headers: p.headers)
                        return nil
                    } catch Trouble.refused(let n) where n == 400 || n == 413 { return f.id }
                }
            }
            for _ in 0..<3 { add() }
            while let bad = try await group.next() {
                if let bad { unreadable.insert(bad) }
                done += 1
                phase = .files(done, list.count)
                add()
            }
        }
    }
}
