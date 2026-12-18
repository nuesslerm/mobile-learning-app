import AppKit
import ApplicationServices
import Foundation

struct AXExtraction {
    let appName: String
    let bundleId: String
    let lines: [String]
    let nodeCount: Int
    let truncated: Bool
}

/// Reads the frontmost app's accessibility tree without Screen Recording. Used only when the user
/// enables "Include Frontmost App Text (AX)"; it cannot see shared-screen video pixels.
enum AXTextExtractor {
    static func isTrusted(prompt: Bool) -> Bool {
        if prompt {
            let options = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
            return AXIsProcessTrustedWithOptions(options)
        }
        return AXIsProcessTrusted()
    }

    private static func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
        var value: CFTypeRef?
        let status = AXUIElementCopyAttributeValue(element, name as CFString, &value)
        return status == .success ? value : nil
    }

    private static func stringAttribute(_ element: AXUIElement, _ name: String) -> String? {
        guard let raw = attribute(element, name) else { return nil }
        if let text = raw as? String { return text }
        if let text = raw as? NSAttributedString { return text.string }
        return nil
    }

    private static let textRoles: Set<String> = [
        "AXStaticText", "AXTextArea", "AXTextField", "AXHeading", "AXLink",
        "AXRow", "AXCell", "AXWebArea", "AXGroup",
    ]

    static func frontmostApp() -> AXExtraction? {
        guard let app = NSWorkspace.shared.frontmostApplication else { return nil }
        let appName = app.localizedName ?? "unknown"
        let bundleId = app.bundleIdentifier ?? ""
        let axApp = AXUIElementCreateApplication(app.processIdentifier)
        AXUIElementSetMessagingTimeout(axApp, 1.0)

        var roots: [AXUIElement] = []
        if let focused = attribute(axApp, kAXFocusedWindowAttribute) {
            roots.append(focused as! AXUIElement)
        } else {
            roots.append(axApp)
        }

        let deadline = CFAbsoluteTimeGetCurrent() + 2.5
        let maxNodes = 6_000
        let maxChars = 80_000
        var lines: [String] = []
        var seen = Set<String>()
        var nodes = 0
        var totalChars = 0
        var truncated = false
        var stack: [(AXUIElement, Int)] = roots.map { ($0, 0) }.reversed()

        while let (element, depth) = stack.popLast() {
            if nodes >= maxNodes || CFAbsoluteTimeGetCurrent() > deadline {
                truncated = true
                break
            }
            nodes += 1
            let role = stringAttribute(element, kAXRoleAttribute) ?? ""
            let candidates = [
                stringAttribute(element, kAXValueAttribute),
                stringAttribute(element, kAXTitleAttribute),
                stringAttribute(element, kAXDescriptionAttribute),
                stringAttribute(element, kAXPlaceholderValueAttribute),
            ]
            if textRoles.contains(role) {
                for candidate in candidates {
                    guard let raw = candidate?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else { continue }
                    let key = role + "\u{1F}" + raw
                    if seen.contains(key) { continue }
                    seen.insert(key)
                    if totalChars + raw.count > maxChars {
                        truncated = true
                        break
                    }
                    totalChars += raw.count
                    lines.append(raw)
                }
            }
            if truncated { break }
            if depth < 60, let children = attribute(element, kAXChildrenAttribute) as? [AXUIElement] {
                for child in children.reversed() {
                    stack.append((child, depth + 1))
                }
            }
        }
        return AXExtraction(appName: appName, bundleId: bundleId, lines: lines, nodeCount: nodes, truncated: truncated)
    }
}
