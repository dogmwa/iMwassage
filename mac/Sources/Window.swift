import AppKit
import ServiceManagement
import SwiftUI

/// What is being typed, and what the window is waiting for.
@MainActor
final class Form: ObservableObject {
    @Published var address = ""
    @Published var code = ""
    @Published var busy = false
    @Published var wrong: String?
    @Published var confirm = false
    @Published var headers: [Store.Header] = []
    @Published var editing = false
    @Published var atLogin = SMAppService.mainApp.status == .enabled
}

struct MainView: View {
    @ObservedObject var engine: Engine
    @ObservedObject var form: Form

    var body: some View {
        VStack(spacing: 0) {
            if engine.saved == nil {
                Connect(engine: engine, form: form)
            } else if !engine.canReadMessages || !(engine.canReadContacts || skipContacts) {
                Access(engine: engine)
            } else if form.editing {
                Edit(engine: engine, form: form)
            } else {
                Status(engine: engine, form: form)
            }
        }
        .padding(.horizontal, 36)
        .padding(.bottom, 32)
        .padding(.top, 12)
        .frame(width: 400)
        .fixedSize()
    }
    /// Refusing contacts is a choice: names stay as numbers and the rest works.
    private var skipContacts: Bool { engine.canReadMessages && (People.status == .denied || People.status == .restricted) }
}

private struct Header: View {
    let title, text: String
    var body: some View {
        VStack(spacing: 0) {
            Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 84, height: 84).padding(.bottom, 12)
            Text(title).font(.title2.weight(.semibold)).padding(.bottom, 6)
            Text(text).foregroundStyle(.secondary).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.bottom, 24)
    }
}

private struct Connect: View {
    @ObservedObject var engine: Engine
    @ObservedObject var form: Form
    var body: some View {
        Header(title: "iMwassage", text: say("Sur le site, ouvrez Réglages, puis « Connecter un Mac » pour obtenir un code.", "On the site, open Settings, then “Connect a Mac” to get a code."))
        VStack(spacing: 10) {
            TextField(say("Adresse du serveur", "Server address"), text: $form.address, prompt: Text(verbatim: "imwassage.example.com"))
            TextField(say("Code", "Code"), text: $form.code, prompt: Text(verbatim: "XXXX-XXXX")).monospaced()
        }
        .textFieldStyle(.roundedBorder).controlSize(.large).labelsHidden().disableAutocorrection(true).onSubmit(go)
        HeaderFields(form: form).padding(.top, 14)
        Text(form.wrong ?? " ").font(.callout).foregroundStyle(.red).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true).padding(.vertical, 8)
        Button(action: go) { Text(form.busy ? say("Connexion…", "Connecting…") : say("Connecter", "Connect")).frame(maxWidth: .infinity) }
            .buttonStyle(.borderedProminent).controlSize(.large).keyboardShortcut(.defaultAction)
            .disabled(form.busy || form.address.isEmpty || form.code.count < 8)
    }
    private func go() {
        guard !form.busy, !form.address.isEmpty, form.code.count >= 8 else { return }
        form.busy = true
        form.wrong = nil
        Task {
            do {
                try await engine.connect(form.address, form.code, form.headers)
                form.code = ""
            } catch { form.wrong = (error as? Trouble)?.text ?? error.localizedDescription }
            form.busy = false
        }
    }
}

/// Name and value pairs. Pasting "Name: value" in the first field fills both.
private struct HeaderFields: View {
    @ObservedObject var form: Form
    var body: some View {
        VStack(spacing: 8) {
            ForEach(form.headers.indices, id: \.self) { i in
                HStack(spacing: 6) {
                    TextField(say("Nom", "Name"), text: Binding(get: { i < form.headers.count ? form.headers[i].name : "" }, set: { name(i, $0) }), prompt: Text(say("Nom", "Name")))
                    TextField(say("Valeur", "Value"), text: Binding(get: { i < form.headers.count ? form.headers[i].value : "" }, set: { if i < form.headers.count { form.headers[i].value = $0 } }), prompt: Text(say("Valeur", "Value")))
                    Button { if i < form.headers.count { form.headers.remove(at: i) } } label: { Image(systemName: "minus.circle") }
                        .buttonStyle(.borderless).accessibilityLabel(say("Retirer", "Remove"))
                }
            }
            Button(say("Ajouter un en-tête…", "Add a Header…")) { form.headers.append(.init()) }.buttonStyle(.link)
        }
        .textFieldStyle(.roundedBorder).labelsHidden().disableAutocorrection(true)
    }
    private func name(_ i: Int, _ text: String) {
        guard i < form.headers.count else { return }
        let parts = text.split(separator: ":", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
        if parts.count == 2, !parts[1].isEmpty { form.headers[i] = .init(name: parts[0], value: parts[1]) } else { form.headers[i].name = text }
    }
}

/// Address and headers of a Mac already connected.
private struct Edit: View {
    @ObservedObject var engine: Engine
    @ObservedObject var form: Form
    var body: some View {
        Header(title: say("Connexion", "Connection"), text: say("Les en-têtes sont envoyés avec chaque demande, pour passer une page de connexion placée devant le serveur.", "Headers are sent with every request, to get past a sign-in page placed in front of the server."))
        TextField(say("Adresse du serveur", "Server address"), text: $form.address).textFieldStyle(.roundedBorder).controlSize(.large).labelsHidden().disableAutocorrection(true).padding(.bottom, 14)
        HeaderFields(form: form)
        Text(form.wrong ?? " ").font(.callout).foregroundStyle(.red).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true).padding(.vertical, 8)
        HStack(spacing: 10) {
            Button(say("Annuler", "Cancel")) { close() }.keyboardShortcut(.cancelAction)
            Button(form.busy ? say("Essai…", "Checking…") : say("Enregistrer", "Save"), action: save).buttonStyle(.borderedProminent).keyboardShortcut(.defaultAction).disabled(form.busy)
        }
        .controlSize(.large).padding(.bottom, 18)
        Button(form.confirm ? say("Confirmer la déconnexion", "Confirm Disconnection") : say("Déconnecter ce Mac", "Disconnect This Mac")) {
            guard form.confirm else { form.confirm = true; return }
            close()
            form.headers = []
            engine.disconnect()
        }
        .buttonStyle(.link)
    }
    private func close() {
        form.wrong = nil
        form.confirm = false
        form.editing = false
    }
    private func save() {
        form.busy = true
        form.wrong = nil
        Task {
            do {
                try await engine.change(form.address, form.headers)
                close()
            } catch { form.wrong = (error as? Trouble)?.text ?? error.localizedDescription }
            form.busy = false
        }
    }
}

private struct Access: View {
    @ObservedObject var engine: Engine
    var body: some View {
        Header(title: say("Deux autorisations", "Two permissions"), text: say("iMwassage lit vos messages et vos contacts pour les envoyer à votre serveur. Il ne change rien sur ce Mac.", "iMwassage reads your messages and contacts to send them to your server. It changes nothing on this Mac."))
        VStack(spacing: 0) {
            row(say("Messages", "Messages"), say("Activez iMwassage dans « Accès complet au disque ».", "Turn on iMwassage in “Full Disk Access”."), engine.canReadMessages) {
                // trying once puts the app in the list
                _ = Messages.allowed
                open("Privacy_AllFiles")
            }
            Divider()
            row(say("Contacts", "Contacts"), say("Pour afficher les noms et les photos.", "To show names and photos."), engine.canReadContacts) {
                if People.status == .notDetermined { Task { _ = await People.ask(); engine.start(everything: true); engine.look() } } else { open("Privacy_Contacts") }
            }
        }
        .padding(.horizontal, 14).background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 12))
    }
    private func open(_ pane: String) { NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?\(pane)")!) }
    private func row(_ title: String, _ text: String, _ done: Bool, _ action: @escaping () -> Void) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                Text(text).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            if done { Image(systemName: "checkmark").foregroundStyle(.green).fontWeight(.semibold).accessibilityLabel(say("Autorisé", "Allowed")) } else { Button(say("Autoriser…", "Allow…"), action: action) }
        }
        .padding(.vertical, 12)
    }
}

private struct Status: View {
    @ObservedObject var engine: Engine
    @ObservedObject var form: Form
    var body: some View {
        Header(title: title, text: engine.trouble ?? text)
        if case .files(let n, let all) = engine.phase {
            ProgressView(value: Double(n), total: Double(all)).padding(.bottom, 20)
        } else if engine.phase != .idle {
            ProgressView().progressViewStyle(.linear).padding(.bottom, 20)
        }
        HStack(spacing: 10) {
            Button(say("Envoyer maintenant", "Send Now")) { engine.start(everything: true) }.disabled(engine.phase != .idle)
            Button(say("Ouvrir le site", "Open the Site")) { engine.saved.map { _ = NSWorkspace.shared.open($0.url) } }.buttonStyle(.borderedProminent)
        }
        .controlSize(.large).padding(.bottom, 24)
        VStack(spacing: 0) {
            HStack {
                Text(say("Ouvrir à la connexion", "Open at Login"))
                Spacer()
                Toggle("", isOn: Binding(get: { form.atLogin }, set: login)).toggleStyle(.switch).labelsHidden().controlSize(.small)
            }
            .padding(.vertical, 11)
            Divider()
            HStack {
                Text(engine.saved?.url.host ?? "").lineLimit(1).truncationMode(.middle)
                Spacer()
                Button(say("Modifier…", "Change…")) {
                    form.address = engine.saved?.url.absoluteString ?? ""
                    form.headers = engine.saved?.headers ?? []
                    form.editing = true
                }
                .buttonStyle(.link)
            }
            .padding(.vertical, 11)
            if Update.possible {
                Divider()
                HStack {
                    Text(say("Mises à jour automatiques", "Automatic Updates"))
                    Spacer()
                    Toggle("", isOn: $engine.automatic).toggleStyle(.switch).labelsHidden().controlSize(.small)
                }
                .padding(.vertical, 11)
            }
            if let v = engine.update {
                Divider()
                HStack {
                    Text(say("Version \(v) disponible", "Version \(v) available"))
                    Spacer()
                    Button(engine.installing ? say("Installation…", "Installing…") : engine.byHand ? say("Télécharger", "Download") : say("Installer", "Install")) { engine.getUpdate() }
                        .buttonStyle(.link).disabled(engine.installing)
                }
                .padding(.vertical, 11)
            }
        }
        .padding(.horizontal, 14).background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 12))
    }
    private func login(_ on: Bool) {
        if on { try? SMAppService.mainApp.register() } else { try? SMAppService.mainApp.unregister() }
        form.atLogin = SMAppService.mainApp.status == .enabled
    }
    private var title: String {
        if engine.trouble != nil { return say("En pause", "Paused") }
        return engine.phase == .idle ? say("À jour", "Up to Date") : say("Envoi en cours", "Sending")
    }
    private var text: String { engine.line }
}

extension Engine {
    /// One line that says what is going on, for the window and the menu.
    var line: String {
        switch phase {
        case .messages: say("Messages…", "Messages…")
        case .contacts: say("Contacts…", "Contacts…")
        case .files(let n, let all): say("Photos et fichiers : \(n) sur \(all)", "Photos and files: \(n) of \(all)")
        case .idle: saved?.last.map { say("Dernier envoi \(when($0))", "Last sent \(when($0))") } ?? say("Pas encore envoyé", "Nothing sent yet")
        }
    }
}
