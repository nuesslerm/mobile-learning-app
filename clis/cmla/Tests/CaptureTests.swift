import Foundation

private actor Rendezvous {
    private var waiting: CheckedContinuation<Void, Never>?

    func meet() async {
        if let waiting {
            waiting.resume()
            self.waiting = nil
        } else {
            await withCheckedContinuation { waiting = $0 }
        }
    }
}

@main
struct CaptureTests {
    private static let doc = Document(scope: "document", blocks: [
        .init(role: "AXHeading", text: "Loop"),
        .init(role: "AXStaticText", text: "    tick()"),
        .init(role: "AXStaticText", text: "    tick()")
    ])
    private static let png = Data([137, 80, 78, 71])

    private static func press(_ mode: InputMode, new: Bool = false) -> Press {
        Press(id: "press", at: 1245, sequence: 3, requested: mode, newProblem: new)
    }

    static func main() async throws {
        // Given a selection only on the document, when reading it, then preserve the exact selected text.
        let selection = "  x <= 2\n  x <= 2"
        let selected = AXTextExtractor.blocks(role: "AXWebArea", value: nil, selection: selection,
                                              visible: false, range: nil)
        let full = AXTextExtractor.blocks(role: "AXTextArea", value: selection, selection: nil,
                                          visible: false, range: CFRange(location: 0, length: 1))

        // Given a clipped editor, when the reported range is invalid, then never emit offscreen content.
        let raw = "🦊  ab\nnot visible"
        func clipped(_ offset: Int, _ count: Int) -> [Document.Block] {
            AXTextExtractor.blocks(role: "AXTextArea", value: raw, selection: "not visible",
                                   visible: true, range: CFRange(location: offset, length: count))
        }
        // Given a zero-length range, when measuring the viewport, then only a fully visible label survives.
        func zeroRange(_ role: String, y: CGFloat) -> [Document.Block] {
            let frame = CGRect(x: 278, y: y, width: 43, height: 2)
            let viewport = CGRect(x: 0, y: 120, width: 1512, height: 863)
            return AXTextExtractor.blocks(role: role, value: "Sample output", selection: nil, visible: true,
                                          range: CFRange(location: 0, length: 0), bounds: frame, viewport: viewport)
        }
        let cases = [
            ("static label in viewport", zeroRange("AXStaticText", y: 350) ==
                [.init(role: "AXStaticText", text: "Sample output")]),
            ("clipped label", zeroRange("AXStaticText", y: 981).isEmpty),
            ("editor with no visible text", zeroRange("AXTextArea", y: 350).isEmpty),
            ("document selection", selected == [.init(role: "AXSelectedText", text: selection)]),
            ("full lines and indentation", full == [.init(role: "AXTextArea", text: selection)]),
            ("UTF-16 clipping", clipped(2, 4) == [.init(role: "AXTextArea", text: "  ab")]),
            ("unavailable range", clipped(-1, 0).isEmpty),
            ("stale range", clipped(5, 800).isEmpty),
            ("split surrogate", clipped(1, 4).isEmpty),
            ("overflowing range", clipped(8, Int.max).isEmpty),
            ("unbounded editor", AXTextExtractor.blocks(role: "AXTextArea", value: raw, selection: nil,
                                                       visible: true, range: nil).isEmpty),
            ("unlocated selection", AXTextExtractor.blocks(role: "AXWebArea", value: nil, selection: selection,
                                                           visible: true, range: nil).isEmpty)
        ]
        for (name, passed) in cases where !passed { FileHandle.standardError.write(Data("failed: \(name)\n".utf8)) }
        guard cases.allSatisfy({ $0.1 }) else { exit(1) }

        // Given browser shortcuts, when no valid preference exists, then both request hybrid.
        for action in [Shortcut.configured, .newProblem] {
            precondition(action.mode(browser: true, selected: InputMode(preference: nil)) == .hybrid)
            precondition(action.mode(browser: true, selected: InputMode(preference: "unknown")) == .hybrid)
            for mode in InputMode.allCases {
                let saved = InputMode(preference: mode.rawValue)
                precondition(action.mode(browser: true, selected: saved) == mode)
                precondition(action.mode(browser: false, selected: saved) == .screenshot)
            }
        }

        // Given explicit shortcuts, when used in another app, then only explicit AX reads text.
        precondition(Shortcut.ax.mode(browser: false, selected: .screenshot) == .ax)
        precondition(Shortcut.screenshot.mode(browser: true, selected: .ax) == .screenshot)

        // Given a sharing label, when resolving the active target, then require a containing browser.
        func window(_ id: UInt32, _ frame: CGRect, _ title: String) -> WindowTarget {
            WindowTarget(pid: 7, id: id, frame: frame, title: title, browser: true)
        }
        let label = window(1, CGRect(x: 112, y: 83, width: 66, height: 20), "Window")
        let browser = window(2, CGRect(x: 102, y: 72, width: 1512, height: 950), "Playground")
        let other = window(3, CGRect(x: 1700, y: 0, width: 1512, height: 950), "Other")
        precondition(WindowTarget.active(in: [label, browser, other]) == browser)
        precondition(WindowTarget.active(in: [label, other]) == nil)
        precondition(WindowTarget.active(in: [browser, other]) == browser)
        precondition(WindowTarget.active(in: []) == nil)

        // Given only one permission, when selecting one input, then never touch the other.
        let ax = await press(.ax).read(until: .now + .seconds(1), text: { doc }, image: { fatalError() })
        precondition(ax?.desktop.ax == doc && ax?.kind == "ax" && ax?.image == nil)
        let shot = await press(.screenshot).read(until: .now + .seconds(1), text: { fatalError() }, image: { png })
        precondition(shot?.image == "data:image/png;base64,iVBORw==" && shot?.desktop.ax == nil)

        // Given two dependent reads, when both start concurrently, then one source contains both.
        let barrier = Rendezvous()
        let hybrid = press(.hybrid)
        let source = await hybrid.read(until: .now + .seconds(1), text: {
            await barrier.meet()
            return doc
        }, image: {
            await barrier.meet()
            return png
        })!
        precondition(source.desktop.ax == doc && source.image == shot?.image && source.desktop.requested == .hybrid)

        // Given a captured destination, when encoding, then one press retains its identity and sequence.
        let request = hybrid.submission(source, selected: "older")
        let json = try JSONSerialization.jsonObject(with: JSONEncoder().encode(request)) as! [String: Any]
        let sources = json["sources"] as! [[String: Any]]
        precondition(sources.count == 1 && sources[0]["id"] as? String == json["id"] as? String)
        precondition(request.mode == "continue" && request.parent == "older")
        precondition(request.sources[0].desktop.sequence == 3 && request.sources[0].at == 1245)
        precondition(press(.hybrid, new: true).submission(source, selected: "older").parent == nil)
        precondition(hybrid.submission(source, selected: nil).mode == "new")

        // Given no readable input, when both fail, then there is no request.
        let empty = await hybrid.read(until: .now + .seconds(1), text: { nil }, image: { nil })
        precondition(empty == nil)
        let partial = await hybrid.read(until: .now + .seconds(1), text: { doc }, image: { nil })
        precondition(partial?.kind == "ax" && partial?.desktop.requested == .hybrid)

        // Given a non-cancellable late read, when time runs out, then deliver only the ready image.
        let late = Rendezvous()
        let timeout = await hybrid.read(until: .now + .milliseconds(50), text: {
            await late.meet()
            return doc
        }, image: { png })
        precondition(timeout?.desktop.ax == nil && timeout?.image == shot?.image)
        await late.meet()

        // Given an insecure remote host, when pairing, then reject it before sending a code.
        do {
            _ = try await IngestClient.pair("http://example.invalid", code: "unused")
            fatalError()
        } catch IngestClient.Failure.invalid {}
        // Given a password, when a URL contains credentials or uses cleartext remotely, then refuse it locally.
        for url in ["https://user@host.invalid", "http://host.invalid", "https://host.invalid?credential=x"] {
            do {
                _ = try await IngestClient.pair(url, credential: "unused", password: true)
                fatalError()
            } catch IngestClient.Failure.invalid {}
        }
        // Given a package, when its server lacks TLS, then the ticket stays on the device.
        do {
            _ = try await IngestClient.claim(.init(origin: "http://127.0.0.1", ticket: "unused"))
            fatalError()
        } catch IngestClient.Failure.invalid {}
        FileHandle.standardOutput.write(Data("12 CMLA behavior groups passed\n".utf8))
    }
}
