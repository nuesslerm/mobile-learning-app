import Foundation

enum InputMode: String, Codable, CaseIterable {
    case ax, screenshot, hybrid

    init(preference: String?) {
        self = preference.flatMap(InputMode.init(rawValue:)) ?? .hybrid
    }

    var title: String {
        switch self {
        case .ax: return "Accessibility text only"
        case .screenshot: return "Screenshot only"
        case .hybrid: return "Text and screenshot"
        }
    }
}

enum Shortcut: Int, CaseIterable {
    case configured = 1, screenshot, ax, newProblem

    var title: String {
        switch self {
        case .configured: return "Capture"
        case .screenshot: return "Screenshot only"
        case .ax: return "Accessibility text only"
        case .newProblem: return "New problem"
        }
    }

    func mode(browser: Bool, selected: InputMode) -> InputMode {
        switch self {
        case .ax: return .ax
        case .screenshot: return .screenshot
        case .configured, .newProblem: return browser ? selected : .screenshot
        }
    }
}

struct Document: Codable, Equatable {
    struct Block: Codable, Equatable {
        let role: String
        let text: String
    }

    let scope: String
    let blocks: [Block]
}

struct Press {
    let id: String
    let at: Int64
    let sequence: Int64
    let requested: InputMode
    let newProblem: Bool

    struct Metadata: Encodable {
        let requested: InputMode
        let sequence: Int64
        let ax: Document?
    }

    struct Source: Encodable {
        let id: String
        let kind: String
        let text = "Window capture"
        let at: Int64
        let image: String?
        let desktop: Metadata
    }

    struct Request: Encodable {
        let id: String
        let mode: String
        let parent: String?
        let sources: [Source]
    }

    private enum Event {
        case text(Document?)
        case image(Data?)
        case timeout
    }

    func read(until deadline: ContinuousClock.Instant,
              text: @escaping @Sendable () async -> Document?,
              image: @escaping @Sendable () async -> Data?) async -> Source? {
        let (events, sink) = AsyncStream<Event>.makeStream()
        var tasks: [Task<Void, Never>] = []
        if requested != .screenshot {
            tasks.append(Task.detached {
                let value = await text()
                if .now < deadline { sink.yield(.text(value)) }
            })
        }
        if requested != .ax {
            tasks.append(Task.detached {
                let value = await image()
                if .now < deadline { sink.yield(.image(value)) }
            })
        }
        // System reads can outlive cancellation. Close the stream without joining a late read.
        let timer = Task.detached {
            try? await Task.sleep(until: deadline, clock: .continuous)
            sink.yield(.timeout)
        }
        defer {
            sink.finish()
            timer.cancel()
            tasks.forEach { $0.cancel() }
        }
        var document: Document?
        var pixels: Data?
        var remaining = tasks.count
        for await event in events {
            switch event {
            case .text(let value): document = value
            case .image(let value): pixels = value
            case .timeout: remaining = 0
            }
            remaining -= 1
            if remaining <= 0 { break }
        }
        guard document != nil || pixels != nil else { return nil }
        return Source(id: id, kind: pixels == nil ? "ax" : "image", at: at,
                      image: pixels.map { "data:image/png;base64," + $0.base64EncodedString() },
                      desktop: Metadata(requested: requested, sequence: sequence, ax: document))
    }

    func submission(_ source: Source, selected: String?) -> Request {
        let parent = newProblem ? nil : selected
        return Request(id: id, mode: parent == nil ? "new" : "continue", parent: parent, sources: [source])
    }
}
