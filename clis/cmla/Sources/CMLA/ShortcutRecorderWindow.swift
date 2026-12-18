import AppKit
import Carbon.HIToolbox

final class ShortcutRecorderView: NSView {
    var onRecord: ((KeyCombo) -> Void)?
    var onCancel: (() -> Void)?

    private let titleLabel = NSTextField(labelWithString: "CMLA Shortcut")
    private let hintLabel = NSTextField(labelWithString: "Press the new key combination now.")
    private let comboLabel: NSTextField
    private let noteLabel = NSTextField(labelWithString: "Use ⌃, ⌥ or ⌘ with a letter, number, symbol, or function key.")
    private let current: KeyCombo
    private var recorded = false

    init(initial: KeyCombo) {
        self.current = initial
        self.comboLabel = NSTextField(labelWithString: initial.displayString)
        super.init(frame: NSRect(x: 0, y: 0, width: 420, height: 172))
        wantsLayer = true
        layer?.backgroundColor = NSColor.windowBackgroundColor.cgColor

        titleLabel.font = NSFont.systemFont(ofSize: 15, weight: .semibold)
        titleLabel.frame = NSRect(x: 24, y: 136, width: 372, height: 20)

        hintLabel.font = NSFont.systemFont(ofSize: 12)
        hintLabel.textColor = .secondaryLabelColor
        hintLabel.lineBreakMode = .byWordWrapping
        hintLabel.maximumNumberOfLines = 2
        hintLabel.frame = NSRect(x: 24, y: 108, width: 372, height: 20)

        comboLabel.font = NSFont.monospacedSystemFont(ofSize: 28, weight: .medium)
        comboLabel.alignment = .center
        comboLabel.frame = NSRect(x: 24, y: 54, width: 372, height: 44)

        noteLabel.font = NSFont.systemFont(ofSize: 11)
        noteLabel.textColor = .tertiaryLabelColor
        noteLabel.alignment = .center
        noteLabel.frame = NSRect(x: 24, y: 18, width: 372, height: 16)

        addSubview(titleLabel)
        addSubview(hintLabel)
        addSubview(comboLabel)
        addSubview(noteLabel)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override var acceptsFirstResponder: Bool { true }

    override func keyDown(with event: NSEvent) {
        guard !recorded else { return }
        if event.keyCode == UInt16(kVK_Escape) {
            onCancel?()
            return
        }
        guard let combo = KeyCombo(event: event) else {
            NSSound.beep()
            hintLabel.stringValue = "That combo needs ⌃, ⌥, ⌘ or a function key — try again."
            return
        }
        recorded = true
        comboLabel.stringValue = combo.displayString
        onRecord?(combo)
    }
}

final class ShortcutRecorderWindowController: NSWindowController, NSWindowDelegate {
    private let onRecord: (KeyCombo) -> Void
    private let onClose: () -> Void
    private let recorderView: ShortcutRecorderView

    init(initial: KeyCombo, onRecord: @escaping (KeyCombo) -> Void, onClose: @escaping () -> Void) {
        self.onRecord = onRecord
        self.onClose = onClose
        self.recorderView = ShortcutRecorderView(initial: initial)
        let panel = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 420, height: 172),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        panel.title = "CMLA Shortcut"
        panel.isReleasedWhenClosed = false
        panel.level = .floating
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        super.init(window: panel)
        panel.delegate = self
        panel.contentView = recorderView
        recorderView.onRecord = { [weak self] combo in
            guard let self else { return }
            self.onRecord(combo)
            self.dismiss()
        }
        recorderView.onCancel = { [weak self] in
            self?.dismiss()
        }
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    func present() {
        guard let window else { return }
        WindowPlacement.activateForPanel()
        WindowPlacement.centerOnCurrentScreen(window)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
        window.makeFirstResponder(recorderView)
    }

    private func dismiss() {
        window?.orderOut(nil)
        close()
        NSApp.setActivationPolicy(.accessory)
    }

    func windowWillClose(_ notification: Notification) {
        onClose()
    }
}
