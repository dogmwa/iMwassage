import Foundation

/// What the app remembers: a small folder in Application Support, readable by you only.
enum Store {
    /// Sent with every request, for servers that sit behind another sign-in.
    struct Header: Codable, Hashable {
        var name = "", value = ""
    }

    struct Saved: Codable {
        var url: URL
        var token: String
        var sent: String?
        var contacts: String?
        var last: Date?
        var headers: [Header]?
        /// The newer version already announced.
        var told: String?
    }

    static let folder: URL = {
        let f = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("iMwassage", isDirectory: true)
        try? FileManager.default.createDirectory(at: f, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        return f
    }()
    private static let file = folder.appendingPathComponent("connection.json")

    static func load() -> Saved? {
        (try? Data(contentsOf: file)).flatMap { try? JSONDecoder().decode(Saved.self, from: $0) }
    }

    static func save(_ s: Saved?) {
        guard let s, let data = try? JSONEncoder().encode(s) else {
            try? FileManager.default.removeItem(at: folder)
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            return
        }
        try? data.write(to: file, options: .atomic)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }
}
