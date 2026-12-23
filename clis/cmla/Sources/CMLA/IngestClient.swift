import Foundation

struct IngestMetadata: Codable {
    let captured_at: String
    let display: String
    let app_name: String?
    let ocr_lines: Int
    let ax_lines: Int
}

struct IngestPayload: Codable {
    let ocr_text: String
    let ax_text: String?
    let metadata: IngestMetadata
}

enum IngestError: LocalizedError {
    case invalidEndpoint
    case server(status: Int, body: String)

    var errorDescription: String? {
        switch self {
        case .invalidEndpoint:
            return "Invalid ingest endpoint URL"
        case .server(let status, let body):
            let trimmed = body.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? "Server returned HTTP \(status)" : "Server returned HTTP \(status): \(trimmed)"
        }
    }
}

enum IngestClient {
    static func send(endpoint: String, token: String?, payload: IngestPayload) async throws {
        guard
            let url = URL(string: endpoint),
            let scheme = url.scheme?.lowercased(),
            scheme == "http" || scheme == "https",
            url.host != nil
        else {
            throw IngestError.invalidEndpoint
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = 30
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token, !token.isEmpty {
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        request.httpBody = try JSONEncoder().encode(payload)
        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw IngestError.server(status: 0, body: "No HTTP response")
        }
        guard (200..<300).contains(http.statusCode) else {
            let body = String(data: data.prefix(300), encoding: .utf8) ?? ""
            throw IngestError.server(status: http.statusCode, body: body)
        }
    }
}
