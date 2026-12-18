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
        panel.title = "CMLA Ingest Server"
        panel.isReleasedWhenClosed = false
        panel.level = .floating
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        super.init(window: panel)
        panel.delegate = self

        let root = NSView(frame: NSRect(x: 0, y: 0, width: 460, height: 248))
        root.wantsLayer = true
        root.layer?.backgroundColor = NSColor.windowBackgroundColor.cgColor

        let heading = NSTextField(labelWithString: "Ingest Server")
        heading.font = NSFont.systemFont(ofSize: 15, weight: .semibold)
        heading.frame = NSRect(x: 24, y: 204, width: 412, height: 20)
        root.addSubview(heading)

        let endpointLabel = NSTextField(labelWithString: "Endpoint URL (leave empty to copy captures to the clipboard)")
        endpointLabel.font = NSFont.systemFont(ofSize: 12)
        endpointLabel.textColor = .secondaryLabelColor
        endpointLabel.frame = NSRect(x: 24, y: 176, width: 412, height: 16)
        root.addSubview(endpointLabel)

        endpointField.placeholderString = "https://host.example/v1/capture"
        endpointField.stringValue = SettingsStore.ingestEndpoint
        endpointField.frame = NSRect(x: 24, y: 146, width: 412, height: 24)
        root.addSubview(endpointField)

        let tokenLabel = NSTextField(labelWithString: "Bearer token (stored in Keychain)")
        tokenLabel.font = NSFont.systemFont(ofSize: 12)
        tokenLabel.textColor = .secondaryLabelColor
        tokenLabel.frame = NSRect(x: 24, y: 118, width: 412, height: 16)
        root.addSubview(tokenLabel)

        tokenField.placeholderString = "Optional device bearer"
        tokenField.stringValue = KeychainStore.readIngestToken()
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

        let saveButton = NSButton(title: "Save", target: self, action: #selector(savePressed))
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

    @objc private func savePressed() {
        let endpoint = endpointField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        if !endpoint.isEmpty {
            guard
                let url = URL(string: endpoint),
                let scheme = url.scheme?.lowercased(),
                (scheme == "http" || scheme == "https"),
                url.host != nil
            else {
                errorLabel.stringValue = "Enter an http(s) URL, or leave empty for clipboard."
                return
            }
        }
        SettingsStore.ingestEndpoint = endpoint
        KeychainStore.saveIngestToken(tokenField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines))
        dismiss()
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
