import AppKit
import ApplicationServices

enum AXTextExtractor {
    static func requestAccess() {
        let options = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true]
        _ = AXIsProcessTrustedWithOptions(options as CFDictionary)
    }

    private static func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
        var value: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
        return value
    }

    private static func frame(_ element: AXUIElement) -> CGRect? {
        guard let pos = attribute(element, kAXPositionAttribute),
              let size = attribute(element, kAXSizeAttribute),
              CFGetTypeID(pos) == AXValueGetTypeID(), CFGetTypeID(size) == AXValueGetTypeID() else { return nil }
        var origin = CGPoint.zero
        var extent = CGSize.zero
        guard AXValueGetValue(pos as! AXValue, .cgPoint, &origin),
              AXValueGetValue(size as! AXValue, .cgSize, &extent) else { return nil }
        return CGRect(origin: origin, size: extent)
    }

    private static func window(_ app: AXUIElement, target: WindowTarget) -> AXUIElement? {
        guard let ref = attribute(app, kAXFocusedWindowAttribute),
              CFGetTypeID(ref) == AXUIElementGetTypeID() else { return nil }
        let result = ref as! AXUIElement
        guard let bounds = frame(result),
              target.frame.insetBy(dx: -2, dy: -2).contains(bounds),
              bounds.insetBy(dx: -2, dy: -2).contains(target.frame) else { return nil }
        return result
    }

    private static func document(_ window: AXUIElement, until deadline: ContinuousClock.Instant) -> AXUIElement? {
        var queue = [window]
        var cursor = 0
        while cursor < min(500, queue.count), !Task.isCancelled, .now < deadline {
            let item = queue[cursor]
            cursor += 1
            let role = attribute(item, kAXRoleAttribute) as? String
            if role == "AXWebArea" { return item }
            if ["AXToolbar", "AXTabGroup", "AXMenuBar", "AXButton", "AXMenu"].contains(role) { continue }
            if let children = attribute(item, kAXChildrenAttribute) as? [AXUIElement] {
                queue.append(contentsOf: children)
            }
        }
        return nil
    }

    private static let fields = ["AXRole", "AXSubrole", "AXValue", "AXTitle", "AXDescription",
                                 "AXSelectedText", "AXChildren", "AXHidden", "AXVisibleCharacterRange"]
    private static let roles: Set<String> = ["AXStaticText", "AXTextArea", "AXTextField", "AXHeading",
        "AXLink", "AXRow", "AXCell", "AXParagraph", "AXCode", "AXImage", "AXColumnHeader", "AXListItem"]

    private static func inside(_ bounds: CGRect?, viewport: CGRect) -> Bool {
        // Chrome clips the reported frame at the viewport edge, even for a multiline label.
        guard let bounds, !bounds.isEmpty else { return false }
        return bounds.minX > viewport.minX && bounds.maxX < viewport.maxX &&
            bounds.minY > viewport.minY && bounds.maxY < viewport.maxY
    }

    static func blocks(role: String, value: String?, selection: String?,
                       visible: Bool, range: CFRange?, bounds: CGRect? = nil,
                       viewport: CGRect = .null) -> [Document.Block] {
        let acceptsValue = roles.contains(role)
        guard acceptsValue || role == "AXWebArea" else { return [] }
        var result = [Document.Block]()
        var text = acceptsValue ? value : nil
        if visible, let original = text {
            // Chrome can report (0, 0) for a whole static label, even when it fits in the viewport.
            let wholeLabel = role == "AXStaticText" && range?.location == 0 && range?.length == 0 &&
                inside(bounds, viewport: viewport)
            if let range, !wholeLabel {
                let units = original.utf16
                guard range.location >= 0, range.location <= units.count,
                      range.length >= 0, range.length <= units.count - range.location else { return [] }
                let lower = units.index(units.startIndex, offsetBy: range.location)
                let upper = units.index(lower, offsetBy: range.length)
                guard let start = String.Index(lower, within: original),
                      let end = String.Index(upper, within: original) else { return [] }
                text = String(original[start..<end])
            } else if role == "AXTextArea" || role == "AXTextField" {
                return []
            }
        }
        if let text, !text.isEmpty { result.append(.init(role: role, text: text)) }
        if let selection, !selection.isEmpty, !visible || text?.contains(selection) == true {
            result.append(.init(role: "AXSelectedText", text: selection))
        }
        return result
    }

    static func read(_ target: WindowTarget, visible: Bool, until deadline: ContinuousClock.Instant) -> Document? {
        guard AXIsProcessTrusted(), !Task.isCancelled else { return nil }
        let app = AXUIElementCreateApplication(target.pid)
        AXUIElementSetMessagingTimeout(app, 0.15)
        guard let focused = window(app, target: target),
              let root = target.browser ? document(focused, until: deadline) : focused else { return nil }
        let url = attribute(root, "AXURL") as? URL
        let viewport = frame(root)?.intersection(target.frame) ?? target.frame
        var stack = [root]
        var evidence = [Document.Block]()
        var bytes = 0
        var count = 0
        while let element = stack.popLast(), count < 6000, evidence.count < 2048,
              bytes < 128 * 1024, !Task.isCancelled, .now < deadline {
            count += 1
            var raw: CFArray?
            guard AXUIElementCopyMultipleAttributeValues(element, fields as CFArray, [], &raw) == .success,
                  let row = raw as? [Any], row.count == fields.count,
                  let role = row[0] as? String, row[1] as? String != "AXSecureTextField",
                  row[7] as? Bool != true else { continue }
            let children = row[6] as? [AXUIElement] ?? []
            stack.append(contentsOf: children.reversed())
            if roles.contains(role) || role == "AXWebArea" {
                let bounds = visible ? frame(element) : nil
                if visible, bounds?.intersects(viewport) != true { continue }
                var value = row[2] as? String ?? (row[2] as? NSAttributedString)?.string
                if children.isEmpty || role == "AXHeading" {
                    value = value ?? row[3] as? String ?? row[4] as? String
                }
                var range: CFRange?
                if visible, CFGetTypeID(row[8] as CFTypeRef) == AXValueGetTypeID() {
                    var r = CFRange()
                    if AXValueGetValue(row[8] as! AXValue, .cfRange, &r) { range = r }
                }
                for block in blocks(role: role, value: value, selection: row[5] as? String,
                                    visible: visible, range: range, bounds: bounds, viewport: viewport) {
                    bytes += block.role.utf8.count + block.text.utf8.count
                    guard bytes <= 128 * 1024, evidence.count < 2048 else { break }
                    evidence.append(block)
                }
            }
        }
        guard !Task.isCancelled, evidence.contains(where: { !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }),
              let latest = window(app, target: target), CFEqual(focused, latest),
              let active = target.browser ? document(latest, until: deadline) : latest,
              CFEqual(active, root), attribute(active, "AXURL") as? URL == url else { return nil }
        return Document(scope: visible ? "visible" : "document", blocks: evidence)
    }
}
