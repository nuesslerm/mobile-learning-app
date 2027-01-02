import AppKit
import ScreenCaptureKit

struct WindowTarget: Equatable {
    let pid: pid_t
    let id: CGWindowID
    let frame: CGRect
    let title: String?
    let browser: Bool

    static func focused() -> WindowTarget? {
        guard let app = NSWorkspace.shared.frontmostApplication,
              app.processIdentifier != getpid(),
              let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements],
                                                     kCGNullWindowID) as? [[String: Any]] else { return nil }
        let browsers = ["com.google.Chrome", "org.mozilla.firefox"]
        let isBrowser = browsers.contains(app.bundleIdentifier ?? "")
        let candidates = list.compactMap { window -> WindowTarget? in
            guard window[kCGWindowOwnerPID as String] as? pid_t == app.processIdentifier,
                  window[kCGWindowLayer as String] as? Int == 0,
                  (window[kCGWindowAlpha as String] as? Double ?? 0) > 0,
                  let id = window[kCGWindowNumber as String] as? CGWindowID,
                  let bounds = window[kCGWindowBounds as String] as? NSDictionary,
                  let frame = CGRect(dictionaryRepresentation: bounds), !frame.isEmpty else { return nil }
            return WindowTarget(pid: app.processIdentifier, id: id, frame: frame,
                                title: window[kCGWindowName as String] as? String, browser: isBrowser)
        }
        return active(in: candidates)
    }

    static func active(in windows: [WindowTarget]) -> WindowTarget? {
        guard let front = windows.first else { return nil }
        // ScreenCaptureKit can put a small sharing label above the browser under its PID.
        guard front.browser && front.frame.height <= 32 else { return front }
        guard front.frame.width <= 160, front.title == "Window" || front.title == nil,
              let next = windows.dropFirst().first, next.pid == front.pid, next.frame.height > 32,
              next.frame.contains(front.frame) else { return nil }
        return next
    }
}

enum CaptureEngine {
    static func image(_ target: WindowTarget) async throws -> Data? {
        guard CGPreflightScreenCaptureAccess(), !Task.isCancelled else { return nil }
        let list = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        guard let window = list.windows.first(where: {
            $0.windowID == target.id && $0.owningApplication?.processID == target.pid
        }), !Task.isCancelled, target == WindowTarget.focused() else { return nil }
        let filter = SCContentFilter(desktopIndependentWindow: window)
        let config = SCStreamConfiguration()
        let scale = CGFloat(filter.pointPixelScale)
        config.width = Int((window.frame.width * scale).rounded())
        config.height = Int((window.frame.height * scale).rounded())
        #if DEBUG
        AppLog.write("frame id=\(target.id) width=\(config.width) height=\(config.height) scale=\(scale) filter=\(filter.contentRect.size)")
        #endif
        config.showsCursor = false
        config.ignoreShadowsSingleWindow = true
        config.captureResolution = .best
        let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
        guard !Task.isCancelled, target == WindowTarget.focused(),
              image.width == config.width, image.height == config.height,
              let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]),
              data.count <= 9 * 1024 * 1024 - 20 else { return nil }
        return data
    }

    static func capture(_ press: Press, from target: WindowTarget, start: ContinuousClock.Instant,
                        budget: Int, visible: Bool) async -> Press.Source? {
        let until = start.advanced(by: .milliseconds(budget))
        let trace = Trace(id: press.id, start: start)
        let source = await press.read(until: until, text: {
            trace.log("ax.start")
            let doc = AXTextExtractor.read(target, visible: visible, until: until)
            trace.log("ax.end blocks=\(doc?.blocks.count ?? 0) bytes=\(doc?.blocks.reduce(0) { $0 + $1.text.utf8.count } ?? 0)")
            return doc
        }, image: {
            trace.log("image.start")
            do {
                let data = try await image(target)
                trace.log("image.end bytes=\(data?.count ?? 0)")
                return data
            } catch {
                trace.log("image.failed code=\((error as NSError).code)")
                return nil
            }
        })
        guard target == WindowTarget.focused() else {
            trace.log("target.changed")
            return nil
        }
        trace.log(source == nil ? "empty" : "ready")
        return source
    }
}
