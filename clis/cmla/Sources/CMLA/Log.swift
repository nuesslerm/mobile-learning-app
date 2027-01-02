import Foundation

struct Trace {
    let id: String
    let start: ContinuousClock.Instant

    func log(_ message: @autoclosure () -> String) {
        #if DEBUG
        let elapsed = start.duration(to: .now).components
        let us = elapsed.seconds * 1_000_000 + elapsed.attoseconds / 1_000_000_000_000
        AppLog.write("id=\(id) us=\(us) \(message())")
        #endif
    }
}

#if DEBUG
enum AppLog {
    private static let lock = NSLock()
    private static let fileURL: URL = {
        let directory = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask).first!
            .appendingPathComponent("Logs", isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory.appendingPathComponent("CMLA.log")
    }()

    static func write(_ message: String) {
        lock.lock()
        defer { lock.unlock() }
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let line = "[\(formatter.string(from: Date()))] \(message)\n"
        guard let data = line.data(using: .utf8) else { return }
        if let handle = try? FileHandle(forWritingTo: fileURL) {
            defer { try? handle.close() }
            handle.seekToEndOfFile()
            handle.write(data)
        } else {
            try? data.write(to: fileURL)
        }
    }
}
#endif
