import AppKit
import Security

/// Replaces the app with the newer one kept by the server, if the same certificate signed both.
enum Update {
    enum Problem: Error { case signature, version, image }

    private static let bundle = Bundle.main.bundleURL

    /// The signature a new version must have: the one of the app that is running.
    private static let rule: SecRequirement? = {
        var me: SecCode?, file: SecStaticCode?, info: CFDictionary?, rule: SecRequirement?
        guard SecCodeCopySelf([], &me) == errSecSuccess, let me, SecCodeCopyStaticCode(me, [], &file) == errSecSuccess, let file,
            SecCodeCopySigningInformation(file, SecCSFlags(rawValue: kSecCSSigningInformation), &info) == errSecSuccess,
            // signed ad hoc, a version has nothing in common with the next one
            let flags = (info as? [CFString: Any])?[kSecCodeInfoFlags] as? UInt32, flags & SecCodeSignatureFlags.adhoc.rawValue == 0,
            SecCodeCopyDesignatedRequirement(file, [], &rule) == errSecSuccess
        else { return nil }
        return rule
    }()

    /// Not from the disk image, nor from a folder that belongs to someone else.
    static var possible: Bool {
        let files = FileManager.default
        return rule != nil && bundle.pathExtension == "app" && files.isWritableFile(atPath: bundle.path) && files.isWritableFile(atPath: bundle.deletingLastPathComponent().path)
    }

    static func install(from server: Server) async throws {
        let image = try await server.get("/api/sync/app")
        try await Task.detached { try replace(with: image) }.value
    }

    private static func replace(with image: Data) throws {
        let files = FileManager.default
        // on the same disk as the app, so that the last step is a simple exchange
        let work = try files.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: bundle, create: true)
        defer { try? files.removeItem(at: work) }
        let disk = work.appendingPathComponent("disk"), dmg = work.appendingPathComponent("new.dmg"), app = work.appendingPathComponent("iMwassage.app")
        try files.createDirectory(at: disk, withIntermediateDirectories: false)
        try image.write(to: dmg)
        try hdiutil("attach", dmg.path, "-readonly", "-nobrowse", "-noautoopen", "-quiet", "-mountpoint", disk.path)
        do {
            defer { try? hdiutil("detach", disk.path, "-force", "-quiet") }
            try files.copyItem(at: disk.appendingPathComponent("iMwassage.app"), to: app)
        }
        var code: SecStaticCode?
        guard let rule, SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code,
            SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate), rule) == errSecSuccess
        else { throw Problem.signature }
        // an older version, even well signed, is never put back
        let info = NSDictionary(contentsOf: app.appendingPathComponent("Contents/Info.plist"))
        guard Engine.newer(info?["CFBundleShortVersionString"] as? String ?? "") else { throw Problem.version }
        _ = try files.replaceItemAt(bundle, withItemAt: app, options: .usingNewMetadataOnly)
    }

    private static func hdiutil(_ words: String...) throws {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/hdiutil")
        p.arguments = words
        try p.run()
        p.waitUntilExit()
        guard p.terminationStatus == 0 else { throw Problem.image }
    }

    /// Opens the new version, then leaves. If it does not open, this one stays.
    @MainActor
    static func restart(window: Bool) async throws {
        let c = NSWorkspace.OpenConfiguration()
        c.createsNewApplicationInstance = true
        c.activates = window
        c.arguments = window ? ["window"] : []
        try await NSWorkspace.shared.openApplication(at: bundle, configuration: c)
        NSApp.terminate(nil)
    }
}

extension Update.Problem: LocalizedError {
    var errorDescription: String? {
        switch self {
        case .signature: say("Cette version n’est pas signée par le même certificat.", "This version is not signed with the same certificate.")
        case .version: say("L’app est déjà à jour.", "The app is already up to date.")
        case .image: say("L’image disque n’a pas pu être ouverte.", "The disk image could not be opened.")
        }
    }
}
