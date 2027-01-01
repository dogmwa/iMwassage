import CoreServices
import Foundation

/// Hears the Messages folder change, so that a new message leaves at once. macOS does the listening: nothing runs in between.
final class Watch {
    private var stream: FSEventStreamRef?
    private let changed: () -> Void

    /// `changed` is called on the main thread.
    init?(_ changed: @escaping () -> Void) {
        self.changed = changed
        var me = FSEventStreamContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
        let flags = kFSEventStreamCreateFlagUseCFTypes | kFSEventStreamCreateFlagFileEvents | kFSEventStreamCreateFlagNoDefer
        stream = FSEventStreamCreate(nil, { _, me, _, paths, _, _ in
            guard let me, let paths = unsafeBitCast(paths, to: NSArray.self) as? [String] else { return }
            // the database and the files received; SQLite's own small files move when we read
            if paths.contains(where: { $0.hasSuffix("/chat.db") || $0.hasSuffix("/chat.db-wal") || $0.contains("/Attachments/") }) {
                Unmanaged<Watch>.fromOpaque(me).takeUnretainedValue().changed()
            }
        }, &me, [Messages.folder.path] as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.5, FSEventStreamCreateFlags(flags))
        guard let stream else { return nil }
        FSEventStreamSetDispatchQueue(stream, .main)
        guard FSEventStreamStart(stream) else { return nil }
    }

    deinit {
        guard let stream else { return }
        FSEventStreamStop(stream)
        FSEventStreamInvalidate(stream)
        FSEventStreamRelease(stream)
    }
}
