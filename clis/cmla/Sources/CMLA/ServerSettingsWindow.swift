import AppKit

final class ServerSettingsWindowController: NSWindowController, NSWindowDelegate {
    private let endpointField = NSTextField(string: "")
    private let tokenField = NSSecureTextField(string: "")
    private let errorLabel = NSTextField(labelWithString: "")
    private let onClose: () -> Void

    init(onClose: @escaping () -> Void) {
        self.onClose = onClose
        let panel = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 460, height: 248),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        panel.title = "CMLA Pair with RCA"
        panel.isReleasedWhenClosed = false
        panel.level = .floating
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        super.init(window: panel)
        panel.delegate = self

        let root = NSView(frame: NSRect(x: 0, y: 0, width: 460, height: 248))
        root.wantsLayer = true
        root.layer?.backgroundColor = NSColor.windowBackgroundColor.cgColor

        let heading = NSTextField(labelWithString: "Pair with RCA")
        heading.font = NSFont.systemFont(ofSize: 15, weight: .semibold)
        heading.frame = NSRect(x: 24, y: 204, width: 412, height: 20)
        root.addSubview(heading)

        let endpointLabel = NSTextField(labelWithString: "RCA address (HTTPS or localhost)")
        endpointLabel.font = NSFont.systemFont(ofSize: 12)
        endpointLabel.textColor = .secondaryLabelColor
        endpointLabel.frame = NSRect(x: 24, y: 176, width: 412, height: 16)
        root.addSubview(endpointLabel)

        endpointField.placeholderString = "https://host.example"
        endpointField.frame = NSRect(x: 24, y: 146, width: 412, height: 24)
        root.addSubview(endpointField)

        let tokenLabel = NSTextField(labelWithString: "Single-use pairing code from RCA")
        tokenLabel.font = NSFont.systemFont(ofSize: 12)
        tokenLabel.textColor = .secondaryLabelColor
        tokenLabel.frame = NSRect(x: 24, y: 118, width: 412, height: 16)
        root.addSubview(tokenLabel)

        tokenField.placeholderString = "Pairing code"
        tokenField.frame = NSRect(x: 24, y: 88, width: 412, height: 24)
        root.addSubview(tokenField)

        errorLabel.font = NSFont.systemFont(ofSize: 11)
        errorLabel.textColor = .systemRed
        errorLabel.frame = NSRect(x: 24, y: 62, width: 412, height: 16)
        root.addSubview(errorLabel)

        let cancelButton = NSButton(title: "Cancel", target: self, action: #selector(cancelPressed))
        cancelButton.bezelStyle = .rounded
        cancelButton.frame = NSRect(x: 262, y: 18, width: 82, height: 30)
        root.addSubview(cancelButton)

        let saveButton = NSButton(title: "Pair", target: self, action: #selector(savePressed))
        saveButton.bezelStyle = .rounded
        saveButton.keyEquivalent = "\r"
        saveButton.frame = NSRect(x: 350, y: 18, width: 86, height: 30)
        root.addSubview(saveButton)

        panel.contentView = root
        panel.initialFirstResponder = endpointField
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    func present() {
        guard let window else { return }
        WindowPlacement.activateForPanel()
        WindowPlacement.centerOnCurrentScreen(window)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
        window.makeFirstResponder(endpointField)
    }

    @objc private func cancelPressed() {
        dismiss()
    }

    @objc private func savePressed(_ sender: NSButton) {
        let address = endpointField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let code = tokenField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        sender.isEnabled = false
        errorLabel.stringValue = "Pairing…"
        Task { @MainActor in
            defer { sender.isEnabled = true }
            do {
                let client = try await IngestClient.pair(address, code: code)
                guard window?.isVisible == true else { return }
                try KeychainStore.save(client)
                dismiss()
            } catch {
                errorLabel.stringValue = "Pairing failed. Check the address and use a fresh code."
            }
        }
    }

    private func dismiss() {
        window?.orderOut(nil)
        close()
    }

    func windowWillClose(_ notification: Notification) {
        NSApp.setActivationPolicy(.accessory)
        onClose()
    }
}
