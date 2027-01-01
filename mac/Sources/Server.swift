import CryptoKit
import Foundation

enum Trouble: Error {
    case address, code, unpaired, unreachable, refused(Int), access, database
    var text: String {
        switch self {
        case .address: say("Adresse incorrecte.", "This address is not valid.")
        case .code: say("Code incorrect ou expiré. Demandez-en un nouveau sur le site.", "Wrong or expired code. Ask the site for a new one.")
        case .unpaired: say("Ce Mac a été retiré du serveur. Connectez-le à nouveau.", "This Mac was removed from the server. Connect it again.")
        case .unreachable: say("Le serveur ne répond pas.", "The server does not answer.")
        case .refused(let n): say("Le serveur a répondu \(n).", "The server answered \(n).")
        case .access: say("L’accès aux messages n’est pas autorisé.", "Access to your messages is not allowed.")
        case .database: say("La copie des messages n’a pas pu être lue.", "The copy of your messages could not be read.")
        }
    }
}

func hex<D: Sequence>(_ digest: D) -> String where D.Element == UInt8 { digest.map { String(format: "%02x", $0) }.joined() }

/// Talks to the iMwassage server. Only sends: nothing here can read a conversation back.
struct Server {
    let url: URL
    var token = ""

    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.timeoutIntervalForRequest = 120
        c.timeoutIntervalForResource = 3600
        c.httpMaximumConnectionsPerHost = 4
        return URLSession(configuration: c)
    }()

    /// Plain http is accepted at home only, where no certificate exists.
    static func isHome(_ host: String) -> Bool {
        if host == "localhost" || host.hasSuffix(".local") || host.hasSuffix(".lan") || !host.contains(".") { return true }
        let n = host.split(separator: ".").compactMap { UInt8($0) }
        guard n.count == 4, host.split(separator: ".").count == 4 else { return false }
        return n[0] == 10 || n[0] == 127 || (n[0] == 192 && n[1] == 168) || (n[0] == 172 && (16...31).contains(n[1])) || (n[0] == 100 && (64...127).contains(n[1]))
    }

    static func address(_ typed: String) throws -> URL {
        var t = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        while t.hasSuffix("/") { t.removeLast() }
        if !t.contains("://") {
            let host = t.split(separator: ":").first.map(String.init) ?? ""
            t = (isHome(host) ? "http://" : "https://") + t
        }
        guard let parts = URLComponents(string: t), let host = parts.host, !host.isEmpty, parts.path.isEmpty, let url = parts.url,
            parts.scheme == "https" || (parts.scheme == "http" && isHome(host))
        else { throw Trouble.address }
        return url
    }

    private func request(_ method: String, _ path: String, _ type: String? = nil) -> URLRequest {
        var r = URLRequest(url: URL(string: url.absoluteString + path)!)
        r.httpMethod = method
        if !token.isEmpty { r.setValue("Bearer " + token, forHTTPHeaderField: "Authorization") }
        if let type { r.setValue(type, forHTTPHeaderField: "Content-Type") }
        return r
    }

    /// Wi-Fi drops: each request gets three chances. Sending the same thing twice is harmless.
    private func finish(tries: Int = 3, _ run: () async throws -> (Data, URLResponse)) async throws -> Data {
        for left in (0..<tries).reversed() {
            do {
                let (data, response) = try await run()
                switch (response as? HTTPURLResponse)?.statusCode ?? 0 {
                case 200..<300: return data
                case 401: throw Trouble.unpaired
                case 500... where left > 0: break
                case let n: throw Trouble.refused(n)
                }
            } catch let t as Trouble { throw t } catch {
                try Task.checkCancellation()
                NSLog("network: %@ %ld", (error as NSError).domain, (error as NSError).code)
                if left == 0 { throw Trouble.unreachable }
            }
            try await Task.sleep(for: .seconds(3 * (tries - left)))
        }
        throw Trouble.unreachable
    }

    @discardableResult
    func call(_ method: String, _ path: String, json: some Encodable, tries: Int = 3) async throws -> Data {
        let body = try JSONEncoder().encode(json), r = request(method, path, "application/json")
        return try await finish(tries: tries) { try await Self.session.upload(for: r, from: body) }
    }

    func get(_ path: String, tries: Int = 3) async throws -> Data {
        let r = request("GET", path)
        return try await finish(tries: tries) { try await Self.session.data(for: r) }
    }

    func put(_ path: String, _ body: Data, type: String = "application/octet-stream", headers: [String: String] = [:]) async throws {
        var r = request("PUT", path, type)
        headers.forEach { r.setValue($1, forHTTPHeaderField: $0) }
        let sent = r
        _ = try await finish { try await Self.session.upload(for: sent, from: body) }
    }

    func put(_ path: String, file: URL, type: String, headers: [String: String]) async throws {
        var r = request("PUT", path, type)
        headers.forEach { r.setValue($1, forHTTPHeaderField: $0) }
        let sent = r
        _ = try await finish { try await Self.session.upload(for: sent, fromFile: file) }
    }

    /// Trades the short code shown by the site for the key of this Mac.
    static func pair(address typed: String, code: String) async throws -> Server {
        struct Hello: Decodable { let app: String }
        struct Key: Decodable { let token: String }
        var s = Server(url: try address(typed))
        guard let hello = try? JSONDecoder().decode(Hello.self, from: try await s.get("/api/hello", tries: 1)), hello.app == "imwassage" else { throw Trouble.unreachable }
        do {
            let d = try await s.call("POST", "/api/pair", json: ["code": code, "name": Host.current().localizedName ?? "Mac"], tries: 1)
            s.token = try JSONDecoder().decode(Key.self, from: d).token
            return s
        } catch Trouble.refused(403) { throw Trouble.code }
    }
}
