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

    static func read(_ target: WindowTarget, visible: Bool, until deadline: ContinuousClock.Instant) -> Document? {
        guard AXIsProcessTrusted(), !Task.isCancelled else { return nil }
        let app = AXUIElementCreateApplication(target.pid)
        AXUIElementSetMessagingTimeout(app, 0.15)
        guard let focused = window(app, target: target),
              let root = target.browser ? document(focused, until: deadline) : focused else { return nil }
        let url = attribute(root, "AXURL") as? URL
        let viewport = frame(root)?.intersection(target.frame) ?? target.frame
        var stack = [root]
        var blocks = [Document.Block]()
        var bytes = 0
        var count = 0
        func append(_ role: String, _ text: String?) {
            guard let text, !text.isEmpty, blocks.count < 2048 else { return }
            bytes += role.utf8.count + text.utf8.count
            if bytes <= 128 * 1024 { blocks.append(.init(role: role, text: text)) }
        }

        while let element = stack.popLast(), count < 6000, blocks.count < 2048,
              bytes < 128 * 1024, !Task.isCancelled, .now < deadline {
            count += 1
            var raw: CFArray?
            guard AXUIElementCopyMultipleAttributeValues(element, fields as CFArray, [], &raw) == .success,
                  let row = raw as? [Any], row.count == fields.count,
                  let role = row[0] as? String, row[1] as? String != "AXSecureTextField",
                  row[7] as? Bool != true else { continue }
            let children = row[6] as? [AXUIElement] ?? []
            if roles.contains(role), !visible || frame(element)?.intersects(viewport) == true {
                var value = row[2] as? String ?? (row[2] as? NSAttributedString)?.string
                if children.isEmpty || role == "AXHeading" {
                    value = value ?? row[3] as? String ?? row[4] as? String
                }
                if visible, let original = value, CFGetTypeID(row[8] as CFTypeRef) == AXValueGetTypeID() {
                    var r = CFRange()
                    if AXValueGetValue(row[8] as! AXValue, .cfRange, &r), r.location >= 0, r.length >= 0,
                       r.location + r.length <= original.utf16.count {
                        value = (original as NSString).substring(with: NSRange(location: r.location, length: r.length))
                    }
                }
                append(role, value)
                if let selection = row[5] as? String, !visible || value?.contains(selection) == true {
                    append("AXSelectedText", selection)
                }
            }
            stack.append(contentsOf: children.reversed())
        }
        guard !Task.isCancelled, blocks.contains(where: { !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }),
              let latest = window(app, target: target), CFEqual(focused, latest),
              let active = target.browser ? document(latest, until: deadline) : latest,
              CFEqual(active, root), attribute(active, "AXURL") as? URL == url else { return nil }
        return Document(scope: visible ? "visible" : "document", blocks: blocks)
    }
}
