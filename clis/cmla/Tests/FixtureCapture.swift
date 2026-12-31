#if DEBUG
import Foundation
import ImageIO

@main
struct FixtureCapture: Decodable {
    let client: IngestClient
    let newProblem: Bool
    let ax: String?
    let image: String?

    private enum Failure: Error { case endpoint, file, document, png, empty }

    private static func bytes(_ path: String, limit: Int) throws -> Data {
        let url = URL(fileURLWithPath: path)
        let info = try url.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
        guard info.isRegularFile == true, let size = info.fileSize, size > 0, size <= limit else {
            throw Failure.file
        }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        guard let data = try file.read(upToCount: limit + 1), data.count == size else { throw Failure.file }
        return data
    }

    private static func document(_ path: String) throws -> Document {
        let doc = try JSONDecoder().decode(Document.self, from: bytes(path, limit: 1024 * 1024))
        guard ["visible", "document"].contains(doc.scope), (1...2048).contains(doc.blocks.count),
              doc.blocks.allSatisfy({ !$0.role.isEmpty && !$0.text.isEmpty }),
              doc.blocks.reduce(0, { $0 + $1.role.utf8.count + $1.text.utf8.count }) <= 128 * 1024 else {
            throw Failure.document
        }
        return doc
    }

    private static func png(_ path: String) throws -> Data {
        let data = try bytes(path, limit: 9 * 1024 * 1024 - 20)
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              CGImageSourceGetType(source) as String? == "public.png",
              CGImageSourceGetCount(source) == 1, CGImageSourceGetStatus(source) == .statusComplete,
              CGImageSourceCopyPropertiesAtIndex(source, 0, nil) != nil else { throw Failure.png }
        return data
    }

    private func send() async throws -> [String: Any] {
        let url = client.endpoint
        guard url.scheme == "ws", ["127.0.0.1", "localhost", "[::1]"].contains(url.host ?? ""),
              url.user == nil, url.password == nil, url.query == nil, url.fragment == nil,
              url.path == "/agent/v1/socket" else { throw Failure.endpoint }
        let document = try ax.map(Self.document)
        let pixels = try image.map(Self.png)
        guard document != nil || pixels != nil else { throw Failure.empty }
        let mode: InputMode = pixels == nil ? .ax : (document == nil ? .screenshot : .hybrid)
        let start = ContinuousClock.now
        let at = Int64(Date().timeIntervalSince1970 * 1000)
        let press = Press(id: UUID().uuidString, at: at, sequence: at, requested: mode, newProblem: newProblem)
        let trace = Trace(id: press.id, start: start)
        guard let receipt = try await client.deliver(press, trace: trace, read: {
            await press.read(until: start.advanced(by: .seconds(1)), text: { document }, image: { pixels })
        }) else { throw Failure.empty }
        return ["ok": true, "fixture": true, "id": press.id, "receipt": receipt, "mode": mode.rawValue,
                "at": at, "sequence": press.sequence]
    }

    static func main() async {
        do {
            let input = try JSONDecoder().decode(Self.self, from: FileHandle.standardInput.readDataToEndOfFile())
            let result = try await input.send()
            FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: result))
        } catch {
            let reason: String
            switch error {
            case Failure.endpoint: reason = "Use a loopback RCA socket"
            case Failure.empty: reason = "No fixture input"
            case is IngestClient.Failure, is URLError: reason = "RCA refused the capture or disconnected"
            default: reason = "Invalid or unavailable AX document or PNG"
            }
            FileHandle.standardOutput.write(Data("{\"ok\":false,\"error\":\"\(reason)\"}".utf8))
            exit(1)
        }
    }
}
#endif
