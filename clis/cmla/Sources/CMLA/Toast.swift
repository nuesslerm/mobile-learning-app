import AppKit

/// Small non-activating floating HUD shown after a capture.
enum Toast {
    private static var current: NSPanel?

    static func show(_ message: String, isError: Bool = false) {
        DispatchQueue.main.async {
            showOnMain(message, isError: isError)
        }
    }

    private static func showOnMain(_ message: String, isError: Bool) {
        if let old = current {
            old.orderOut(nil)
            old.close()
            current = nil
        }
        let font = NSFont.systemFont(ofSize: 13, weight: .medium)
        let attributes: [NSAttributedString.Key: Any] = [.font: font]
        let measured = (message as NSString).size(withAttributes: attributes)
        let width = min(max(measured.width + 32, 160), 620)
        let height: CGFloat = 38
        let panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: width, height: height),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.level = .floating
        panel.ignoresMouseEvents = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        panel.isReleasedWhenClosed = false

        let effect = NSVisualEffectView(frame: NSRect(x: 0, y: 0, width: width, height: height))
        effect.material = .hudWindow
        effect.blendingMode = .behindWindow
        effect.state = .active
        effect.wantsLayer = true
        effect.layer?.cornerRadius = 10
        effect.layer?.masksToBounds = true

        let label = NSTextField(labelWithString: message)
        label.font = font
        label.textColor = isError ? NSColor.systemRed : NSColor.labelColor
        label.alignment = .center
        label.lineBreakMode = .byTruncatingTail
        label.frame = NSRect(x: 16, y: (height - measured.height) / 2, width: width - 32, height: measured.height)
        effect.addSubview(label)
        panel.contentView = effect

        if let screen = NSScreen.main ?? NSScreen.screens.first {
            let visible = screen.visibleFrame
            let x = visible.maxX - width - 16
            let y = visible.maxY - height - 12
            panel.setFrameOrigin(NSPoint(x: x, y: y))
        }
        panel.alphaValue = 0
        panel.orderFrontRegardless()
        current = panel
        NSAnimationContext.runAnimationGroup({ context in
            context.duration = 0.15
            panel.animator().alphaValue = 1
        })
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.2) {
            guard current === panel else { return }
            NSAnimationContext.runAnimationGroup({ context in
                context.duration = 0.25
                panel.animator().alphaValue = 0
            }, completionHandler: {
                panel.orderOut(nil)
                panel.close()
                if current === panel { current = nil }
            })
        }
    }
}
