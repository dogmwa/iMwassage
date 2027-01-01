import AppKit
import Combine
import SwiftUI
import UserNotifications

@MainActor
final class App: NSObject, NSApplicationDelegate, NSWindowDelegate, NSMenuDelegate, UNUserNotificationCenterDelegate {
    let engine = Engine(), form = Form()
    private var window: NSWindow?
    private var item: NSStatusItem?
    private var timers: [Timer] = []
    private var changes: AnyCancellable?

    func applicationDidFinishLaunching(_ note: Notification) {
        NSApp.mainMenu = mainMenu()
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.image = NSImage(systemSymbolName: "arrow.up.message", accessibilityDescription: "iMwassage")
        item.menu = NSMenu()
        item.menu?.delegate = self
        self.item = item
        changes = engine.$trouble.sink { [weak item] t in
            item?.button?.image = NSImage(systemSymbolName: t == nil ? "arrow.up.message" : "exclamationmark.message", accessibilityDescription: "iMwassage")
        }
        UNUserNotificationCenter.current().delegate = self
        engine.announce = Self.announce
        every(300) { $0.engine.start() }
        // permissions are given in System Settings: notice it without a restart
        every(2) { if $0.window?.isVisible == true { let was = $0.engine.ready; $0.engine.look(); if !was && $0.engine.ready { $0.engine.start() } } }
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [engine] _ in
            // the network needs a moment after sleep
            DispatchQueue.main.asyncAfter(deadline: .now() + 15) { engine.start() }
        }
        if engine.ready { engine.start(everything: true) } else { show() }
    }

    private func every(_ seconds: TimeInterval, _ run: @escaping @MainActor (App) -> Void) {
        let t = Timer(timeInterval: seconds, repeats: true) { [weak self] _ in MainActor.assumeIsolated { if let self { run(self) } } }
        t.tolerance = seconds / 10
        RunLoop.main.add(t, forMode: .common)
        timers.append(t)
    }

    /// Said once for each version. Without the permission, the menu and the window still say it.
    private static func announce(_ version: String) {
        UNUserNotificationCenter.current().requestAuthorization(options: .alert) { allowed, _ in
            guard allowed else { return }
            let c = UNMutableNotificationContent()
            c.title = say("iMwassage \(version) est disponible", "iMwassage \(version) is available")
            c.body = say("Cliquez pour télécharger la nouvelle version.", "Click to download the new version.")
            UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "update", content: c, trigger: nil))
        }
    }
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler done: @escaping () -> Void) {
        DispatchQueue.main.async { self.engine.download(); done() }
    }

    /// The window is an ordinary one; once closed, only the menu bar icon stays.
    @objc func show() {
        if window == nil {
            let host = NSHostingController(rootView: MainView(engine: engine, form: form))
            host.sizingOptions = .preferredContentSize
            let w = NSWindow(contentViewController: host)
            w.styleMask = [.titled, .closable, .miniaturizable, .fullSizeContentView]
            w.title = "iMwassage"
            w.titleVisibility = .hidden
            w.titlebarAppearsTransparent = true
            w.isMovableByWindowBackground = true
            w.isReleasedWhenClosed = false
            w.delegate = self
            w.center()
            window = w
        }
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
        window?.makeKeyAndOrderFront(nil)
    }
    func windowWillClose(_ note: Notification) { NSApp.setActivationPolicy(.accessory) }
    func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool { show(); return true }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        menu.autoenablesItems = false
        let state = menu.addItem(withTitle: engine.saved == nil ? say("Pas connecté", "Not connected") : engine.trouble ?? engine.line, action: nil, keyEquivalent: "")
        state.isEnabled = false
        menu.addItem(.separator())
        if engine.ready {
            add(menu, say("Envoyer maintenant", "Send Now"), #selector(send)).isEnabled = engine.phase == .idle
            add(menu, say("Ouvrir le site", "Open the Site"), #selector(site))
        }
        if let v = engine.update { add(menu, say("Télécharger la version \(v)…", "Download Version \(v)…"), #selector(download)) }
        add(menu, say("Ouvrir iMwassage…", "Open iMwassage…"), #selector(show))
        menu.addItem(.separator())
        menu.addItem(withTitle: say("Quitter", "Quit"), action: #selector(NSApplication.terminate), keyEquivalent: "q")
    }
    @discardableResult private func add(_ menu: NSMenu, _ title: String, _ action: Selector) -> NSMenuItem {
        let i = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
        i.target = self
        return i
    }
    @objc private func send() { engine.start(everything: true) }
    @objc private func download() { engine.download() }
    @objc private func site() { engine.saved.map { _ = NSWorkspace.shared.open($0.url) } }

    /// Copy, paste, close and quit need a menu to exist.
    private func mainMenu() -> NSMenu {
        let bar = NSMenu()
        func sub(_ title: String, _ items: [(String, Selector, String)]) {
            let m = NSMenu(title: title)
            items.forEach { m.addItem(withTitle: $0.0, action: $0.1, keyEquivalent: $0.2) }
            bar.addItem(withTitle: title, action: nil, keyEquivalent: "").submenu = m
        }
        sub("iMwassage", [(say("À propos d’iMwassage", "About iMwassage"), #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""), (say("Quitter", "Quit"), #selector(NSApplication.terminate), "q")])
        sub(say("Édition", "Edit"), [(say("Couper", "Cut"), #selector(NSText.cut), "x"), (say("Copier", "Copy"), #selector(NSText.copy(_:)), "c"), (say("Coller", "Paste"), #selector(NSText.paste), "v"), (say("Tout sélectionner", "Select All"), #selector(NSText.selectAll), "a")])
        sub(say("Fenêtre", "Window"), [(say("Fermer", "Close"), #selector(NSWindow.performClose), "w"), (say("Placer dans le Dock", "Minimize"), #selector(NSWindow.performMiniaturize), "m")])
        return bar
    }
}

// Without a window: `iMwassage pair <address> <code> ["Name: value" …]`, then `iMwassage sync`.
let words = CommandLine.arguments.dropFirst()
if let verb = words.first, ["pair", "sync"].contains(verb) {
    Task { @MainActor in
        let engine = Engine()
        do {
            if verb == "pair", words.count >= 3 {
                let s = try await Server.pair(address: words[words.startIndex + 1], code: words[words.startIndex + 2], headers: words.dropFirst(3).map { h in
                    let p = h.split(separator: ":", maxSplits: 1).map(String.init)
                    return Store.Header(name: p.first ?? "", value: p.count == 2 ? p[1] : "")
                })
                Store.save(Store.Saved(url: s.url, token: s.token, headers: s.headers))
                print("connected to \(s.url.absoluteString)")
            } else {
                guard engine.ready else { throw engine.saved == nil ? Trouble.unpaired : Trouble.access }
                if let t = await engine.once() { print(t); exit(1) }
                print("sent")
            }
            exit(0)
        } catch {
            print((error as? Trouble)?.text ?? error.localizedDescription)
            exit(1)
        }
    }
    dispatchMain()
}
let delegate = MainActor.assumeIsolated { App() }
NSApplication.shared.delegate = delegate
NSApplication.shared.setActivationPolicy(.accessory)
NSApplication.shared.run()
