import CryptoKit
import Foundation
import SQLite3

/// The Messages folder. Opened for reading only, never changed.
enum Messages {
    static let folder = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Messages", isDirectory: true)
    static let database = folder.appendingPathComponent("chat.db")
    static let block = 256 * 1024

    static var allowed: Bool {
        guard let h = try? FileHandle(forReadingFrom: database) else { return false }
        defer { try? h.close() }
        return (try? h.read(upToCount: 16))?.count == 16
    }

    /// Moves every time Messages writes something.
    static var stamp: String {
        ["chat.db", "chat.db-wal"].map { name in
            let a = try? FileManager.default.attributesOfItem(atPath: folder.appendingPathComponent(name).path)
            return "\((a?[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0)/\(a?[.size] as? Int ?? 0)"
        }.joined(separator: " ")
    }

    /// A consistent copy, made by SQLite itself while Messages keeps working.
    static func snapshot() throws -> URL {
        let copy = Store.folder.appendingPathComponent("copy.db")
        var from: OpaquePointer?, to: OpaquePointer?
        defer { sqlite3_close(from); sqlite3_close(to) }
        guard sqlite3_open_v2(database.path, &from, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { throw Trouble.access }
        sqlite3_busy_timeout(from, 10_000)
        try? FileManager.default.removeItem(at: copy)
        guard sqlite3_open_v2(copy.path, &to, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE, nil) == SQLITE_OK else { throw Trouble.database }
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: copy.path)
        guard let backup = sqlite3_backup_init(to, "main", from, "main") else { throw Trouble.database }
        let step = sqlite3_backup_step(backup, -1)
        guard sqlite3_backup_finish(backup) == SQLITE_OK, step == SQLITE_DONE else { throw Trouble.database }
        return copy
    }

    struct Manifest: Codable {
        var size = 0
        var blocks: [String] = []
        var name: String { hex(SHA256.hash(data: Data(blocks.joined().utf8))) }
    }

    static func manifest(of file: URL) throws -> Manifest {
        let h = try FileHandle(forReadingFrom: file)
        defer { try? h.close() }
        var m = Manifest()
        while let d = try h.read(upToCount: block), !d.isEmpty {
            m.size += d.count
            m.blocks.append(hex(SHA256.hash(data: d)))
        }
        return m
    }

    /// The server names a file with the path found in the database. Anything outside the Messages folder is refused.
    static func file(_ path: String) -> URL? {
        let u = URL(fileURLWithPath: (path as NSString).expandingTildeInPath).resolvingSymlinksInPath()
        let root = folder.resolvingSymlinksInPath().path + "/"
        guard u.path.hasPrefix(root), (try? u.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true else { return nil }
        return u
    }
}
