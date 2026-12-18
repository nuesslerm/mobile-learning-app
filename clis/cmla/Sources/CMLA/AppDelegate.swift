import AppKit
import Carbon.HIToolbox
import CoreGraphics
import Foundation
import os
import ServiceManagement

enum CaptureOutcome {
    case success(ocrLines: [String], ax: AXExtraction?, capture: ScreenCapture, durationMs: Int)
    case failure(String)
}

enum CaptureRunner {
    static func run(includeAX: Bool) async -> CaptureOutcome {
        let start = CFAbsoluteTimeGetCurrent()
        do {
            let capture = try await CaptureEngine.captureMainDisplay()
            let afterCapture = CFAbsoluteTimeGetCurrent()
            let ocrLines = try CaptureEngine.recognizeText(in: capture.image)
            let afterOCR = CFAbsoluteTimeGetCurrent()
            var ax: AXExtraction?
            if includeAX, AXTextExtractor.isTrusted(prompt: false) {
                ax = AXTextExtractor.frontmostApp()
            }
            let afterAX = CFAbsoluteTimeGetCurrent()
            let elapsed = Int((afterAX - start) * 1000)
            AppLog.write("capture.ok ocr_lines=\(ocrLines.count) ax_lines=\(ax?.lines.count ?? 0) capture_ms=\(Int((afterCapture - start) * 1000)) ocr_ms=\(Int((afterOCR - afterCapture) * 1000)) ax_ms=\(Int((afterAX - afterOCR) * 1000)) total_ms=\(elapsed)")
            return .success(ocrLines: ocrLines, ax: ax, capture: capture, durationMs: elapsed)
        } catch {
            AppLog.write("capture.error \(error.localizedDescription)")
            return .failure(error.localizedDescription)
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let logger = Logger(subsystem: "com.pangyo.cmla", category: "app")
    private var statusItem: NSStatusItem!
    private var menu: NSMenu!
    private var shortcut: KeyCombo = SettingsStore.loadShortcut()
    private var busy = false
    private var lastCaptureText: String?
    private var lastCaptureSummary = "No captures yet"
    private var recorderController: ShortcutRecorderWindowController?
    private var serverController: ServerSettingsWindowController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = statusItem.button {
            button.title = "CMLA"
            button.toolTip = "CMLA — capture screen text"
        }
        menu = NSMenu()
        menu.autoenablesItems = false
        menu.delegate = self
        statusItem.menu = menu
        rebuildMenu()
        installHotKey()

        if !CaptureEngine.screenRecordingGranted() && !SettingsStore.didPromptScreenRecording {
            SettingsStore.didPromptScreenRecording = true
            CaptureEngine.requestScreenRecording()
        }
        logger.info("cmla.launched shortcut=\(self.shortcut.displayString, privacy: .public)")
        AppLog.write("launched shortcut=\(self.shortcut.displayString) screen_recording=\(CaptureEngine.screenRecordingGranted()) ax=\(AXTextExtractor.isTrusted(prompt: false))")
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }

    // MARK: - Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        rebuildMenu()
    }

    private func makeItem(_ title: String, _ action: Selector?, enabled: Bool = true, state: NSControl.StateValue = .off) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
        item.target = self
        item.isEnabled = enabled
        item.state = state
        return item
    }

    private func rebuildMenu() {
        guard let menu else { return }
        menu.removeAllItems()

        menu.addItem(makeItem("Capture Now   \(shortcut.displayString)", #selector(captureAction)))

        let shortcutMenu = NSMenu(title: "Shortcut")
        shortcutMenu.autoenablesItems = false
        shortcutMenu.addItem(makeItem("Current: \(shortcut.displayString)", nil, enabled: false))
        shortcutMenu.addItem(makeItem("Record Shortcut…", #selector(recordShortcutAction)))
        shortcutMenu.addItem(makeItem("Reset to Default (\(KeyCombo.default.displayString))", #selector(resetShortcutAction)))
        let shortcutItem = NSMenuItem(title: "Shortcut", action: nil, keyEquivalent: "")
        shortcutItem.submenu = shortcutMenu
        menu.addItem(shortcutItem)

        menu.addItem(makeItem("Include Frontmost App Text (AX)", #selector(toggleAXAction), state: SettingsStore.includeAX ? .on : .off))
        if SettingsStore.includeAX && !AXTextExtractor.isTrusted(prompt: false) {
            menu.addItem(makeItem("Grant Accessibility…", #selector(grantAccessibilityAction)))
        }
        menu.addItem(.separator())

        if CaptureEngine.screenRecordingGranted() {
            menu.addItem(makeItem("Screen Recording: Granted", nil, enabled: false))
        } else {
            menu.addItem(makeItem("Grant Screen Recording…", #selector(grantScreenRecordingAction)))
        }

        let endpoint = SettingsStore.ingestEndpoint.trimmingCharacters(in: .whitespacesAndNewlines)
        menu.addItem(makeItem(endpoint.isEmpty ? "Ingest Server: Clipboard" : "Ingest Server…", #selector(openServerSettingsAction)))

        menu.addItem(makeItem("Copy Last Capture", #selector(copyLastCaptureAction), enabled: lastCaptureText != nil))
        menu.addItem(makeItem(lastCaptureSummary, nil, enabled: false))
        menu.addItem(.separator())

        let loginOn = SMAppService.mainApp.status == .enabled
        menu.addItem(makeItem("Start at Login", #selector(toggleLoginAction), state: loginOn ? .on : .off))
        menu.addItem(.separator())
        let quit = NSMenuItem(title: "Quit CMLA", action: #selector(quitAction), keyEquivalent: "q")
        quit.target = self
        quit.keyEquivalentModifierMask = [.command]
        menu.addItem(quit)
    }

    // MARK: - Hotkey

    private func installHotKey() {
        let status = HotKeyManager.shared.register(shortcut) { [weak self] in
            self?.captureNow()
        }
        AppLog.write("hotkey.register combo=\(shortcut.displayString) status=\(status)")
        if status != noErr {
            logger.error("hotkey.register_failed status=\(status, privacy: .public)")
            Toast.show("Shortcut \(shortcut.displayString) could not be registered", isError: true)
        }
    }

    // MARK: - Capture

    @objc private func captureAction() {
        captureNow()
    }

    private func captureNow() {
        guard !busy else { return }
        guard CaptureEngine.screenRecordingGranted() else {
            CaptureEngine.requestScreenRecording()
            Toast.show("Grant Screen Recording to CMLA", isError: true)
            return
        }
        busy = true
        statusItem.button?.title = "CMLA…"
        let includeAX = SettingsStore.includeAX
        Task.detached(priority: .userInitiated) { [weak self] in
            let outcome = await CaptureRunner.run(includeAX: includeAX)
            DispatchQueue.main.async {
                self?.handleOutcome(outcome)
            }
        }
    }

    private func handleOutcome(_ outcome: CaptureOutcome) {
        busy = false
        statusItem.button?.title = "CMLA"
        switch outcome {
        case .failure(let message):
            lastCaptureSummary = "Last capture: failed"
            logger.error("capture.failed \(message, privacy: .public)")
            Toast.show("Capture failed: \(message)", isError: true)
        case .success(let ocrLines, let ax, let capture, let durationMs):
            let ocrText = ocrLines.joined(separator: "\n")
            var fullText = ocrText
            if let ax, !ax.lines.isEmpty {
                fullText += "\n\n--- Frontmost app text (\(ax.appName)) ---\n" + ax.lines.joined(separator: "\n")
            }
            lastCaptureText = fullText
            let formatter = DateFormatter()
            formatter.dateFormat = "HH:mm:ss"
            let stamp = formatter.string(from: capture.capturedAt)
            let lineCount = ocrLines.count
            let axLineCount = ax?.lines.count ?? 0
            logger.info("capture.succeeded ocr_lines=\(lineCount, privacy: .public) ax_lines=\(axLineCount, privacy: .public) duration_ms=\(durationMs, privacy: .public)")

            let endpoint = SettingsStore.ingestEndpoint.trimmingCharacters(in: .whitespacesAndNewlines)
            if endpoint.isEmpty {
                copyToClipboard(fullText)
                lastCaptureSummary = "Last capture \(stamp): \(lineCount) lines, \(durationMs) ms — copied"
                Toast.show("Captured \(lineCount) lines — copied to clipboard")
                return
            }

            let payload = IngestPayload(
                ocr_text: ocrText,
                ax_text: (ax?.lines.isEmpty == false) ? ax?.lines.joined(separator: "\n") : nil,
                metadata: IngestMetadata(
                    captured_at: ISO8601DateFormatter().string(from: capture.capturedAt),
                    display: "main",
                    app_name: ax?.appName,
                    ocr_lines: lineCount,
                    ax_lines: axLineCount
                )
            )
            let token = KeychainStore.readIngestToken()
            lastCaptureSummary = "Last capture \(stamp): \(lineCount) lines — sending…"
            Task.detached(priority: .userInitiated) {
                do {
                    try await IngestClient.send(endpoint: endpoint, token: token, payload: payload)
                    DispatchQueue.main.async { [weak self] in
                        self?.lastCaptureSummary = "Last capture \(stamp): \(lineCount) lines — sent"
                        Toast.show("Captured \(lineCount) lines — sent to server")
                    }
                } catch {
                    let message = error.localizedDescription
                    DispatchQueue.main.async { [weak self] in
                        self?.copyToClipboard(fullText)
                        self?.lastCaptureSummary = "Last capture \(stamp): \(lineCount) lines — upload failed, copied"
                        Toast.show("Upload failed: \(message) — copied to clipboard", isError: true)
                    }
                }
            }
        }
    }

    private func copyToClipboard(_ text: String) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }

    // MARK: - Actions

    @objc private func recordShortcutAction() {
        DispatchQueue.main.async { [weak self] in
            self?.presentShortcutRecorder()
        }
    }

    private func presentShortcutRecorder() {
        guard recorderController == nil else { return }
        let controller = ShortcutRecorderWindowController(
            initial: shortcut,
            onRecord: { [weak self] combo in
                self?.applyShortcut(combo)
            },
            onClose: { [weak self] in
                self?.recorderController = nil
            }
        )
        recorderController = controller
        controller.present()
    }

    private func applyShortcut(_ combo: KeyCombo) {
        AppLog.write("shortcut.changed \(combo.displayString)")
        shortcut = combo
        SettingsStore.saveShortcut(combo)
        installHotKey()
        Toast.show("Shortcut set to \(combo.displayString)")
        logger.info("shortcut.changed \(combo.displayString, privacy: .public)")
    }

    @objc private func resetShortcutAction() {
        applyShortcut(.default)
    }

    @objc private func toggleAXAction() {
        SettingsStore.includeAX.toggle()
        if SettingsStore.includeAX, !AXTextExtractor.isTrusted(prompt: true) {
            Toast.show("Grant Accessibility to CMLA to include app text", isError: true)
        }
    }

    @objc private func grantAccessibilityAction() {
        _ = AXTextExtractor.isTrusted(prompt: true)
    }

    @objc private func grantScreenRecordingAction() {
        CaptureEngine.requestScreenRecording()
    }

    @objc private func openServerSettingsAction() {
        DispatchQueue.main.async { [weak self] in
            self?.presentServerSettings()
        }
    }

    private func presentServerSettings() {
        guard serverController == nil else { return }
        let controller = ServerSettingsWindowController { [weak self] in
            self?.serverController = nil
        }
        serverController = controller
        controller.present()
    }

    @objc private func copyLastCaptureAction() {
        guard let text = lastCaptureText else { return }
        copyToClipboard(text)
        Toast.show("Copied last capture to clipboard")
    }

    @objc private func toggleLoginAction() {
        let service = SMAppService.mainApp
        do {
            if service.status == .enabled {
                try service.unregister()
                Toast.show("Start at Login off")
            } else {
                try service.register()
                Toast.show("Start at Login on")
            }
        } catch {
            logger.error("login_item.failed \(error.localizedDescription, privacy: .public)")
            Toast.show("Start at Login failed: \(error.localizedDescription)", isError: true)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
        }
    }

    @objc private func quitAction() {
        NSApp.terminate(nil)
    }
}
