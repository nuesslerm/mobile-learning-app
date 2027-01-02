import Foundation

private final class SameHost: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

struct IngestClient: Codable {
    let endpoint: URL
    private let token: String

    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.httpShouldSetCookies = false
        config.timeoutIntervalForRequest = 35
        return URLSession(configuration: config, delegate: SameHost(), delegateQueue: nil)
    }()

    enum Failure: Error { case invalid, refused, disconnected }

    static func pair(_ address: String, code: String) async throws -> Self {
        try await pair(address, credential: code, password: false)
    }

    static func pair(_ address: String, credential: String, password: Bool) async throws -> Self {
        try await redeem(address, credential: credential, field: password ? "password" : "code")
    }

    struct Package: Decodable {
        let origin: String
        let ticket: String
    }

    static func claim(_ package: Package) async throws -> Self {
        guard package.origin.hasPrefix("https://") else { throw Failure.invalid }
        let client = try await redeem(package.origin, credential: package.ticket, field: "ticket")
        _ = try await client.destination()
        return client
    }

    private static func redeem(_ address: String, credential: String, field: String) async throws -> Self {
        guard var url = URLComponents(string: address), let host = url.host, !host.isEmpty,
              url.user == nil, url.password == nil, url.query == nil, url.fragment == nil,
              url.path.isEmpty || url.path == "/",
              url.scheme == "https" || (url.scheme == "http" && ["127.0.0.1", "localhost", "[::1]"].contains(host)),
              !credential.isEmpty else { throw Failure.invalid }
        url.path = field == "ticket" ? "/agent/v1/pair/claim" : "/agent/v1/pair/redeem"
        guard let redeem = url.url else { throw Failure.invalid }
        var request = URLRequest(url: redeem, timeoutInterval: 8)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode([field: credential])
        let (data, response) = try await session.data(for: request)
        struct Pair: Decodable { let token: String }
        guard let status = response as? HTTPURLResponse, (200..<300).contains(status.statusCode),
              let pair = try? JSONDecoder().decode(Pair.self, from: data), !pair.token.isEmpty else {
            throw Failure.refused
        }
        url.scheme = url.scheme == "https" ? "wss" : "ws"
        url.path = "/agent/v1/socket"
        guard let endpoint = url.url else { throw Failure.invalid }
        return Self(endpoint: endpoint, token: pair.token)
    }

    private struct Call<Params: Encodable>: Encodable {
        let id = 1
        let method: String
        let params: Params
    }

    private struct Reply: Decodable {
        struct Result: Decodable {
            let selected: String?
            let id: String?
        }
        let id: Int
        let result: Result?
    }

    private func call<T: Encodable>(_ method: String, _ params: T) async throws -> Reply.Result {
        var request = URLRequest(url: endpoint)
        request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization")
        let socket = Self.session.webSocketTask(with: request)
        socket.resume()
        defer { socket.cancel(with: .normalClosure, reason: nil) }
        let timeout = Task {
            try await Task.sleep(for: .seconds(method == "problem.destination" ? 4 : 40))
            socket.cancel()
        }
        defer { timeout.cancel() }
        let encoder = JSONEncoder()
        encoder.outputFormatting = .withoutEscapingSlashes
        let bytes = try encoder.encode(Call(method: method, params: params))
        try await socket.send(.string(String(decoding: bytes, as: UTF8.self)))
        let data: Data
        switch try await socket.receive() {
        case .string(let s): data = Data(s.utf8)
        case .data(let d): data = d
        @unknown default: throw Failure.disconnected
        }
        let reply = try JSONDecoder().decode(Reply.self, from: data)
        guard reply.id == 1, let result = reply.result else { throw Failure.refused }
        return result
    }

    func destination() async throws -> String? {
        try await call("problem.destination", [String: String]()).selected
    }

    func deliver(_ press: Press, trace: Trace, read: () async -> Press.Source?) async throws -> String? {
        async let selected = press.newProblem ? nil : try destination()
        guard let source = await read() else { return nil }
        let request = press.submission(source, selected: try await selected)
        trace.log("submit")
        guard let id = try await call("problem.capture", request).id else { throw Failure.refused }
        trace.log("receipt")
        return id
    }
}
