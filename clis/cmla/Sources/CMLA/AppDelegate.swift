import AppKit
import ServiceManagement

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private var statusItem: NSStatusItem!
    private var unavailable = Set<Shortcut>()
    private var recorder: ShortcutRecorderWindowController?
    private var settings: ServerSettingsWindowController?
    private var client: IngestClient?

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        statusItem.button?.title = "CMLA"
        let menu = NSMenu()
        menu.autoenablesItems = false
        menu.delegate = self
        statusItem.menu = menu
        client = KeychainStore.load()
        HotKeyManager.shared.onPress = { [weak self] in self?.capture($0) }
        for action in Shortcut.allCases {
            if !HotKeyManager.shared.register(action, combo: SettingsStore.shortcut(action)) {
                unavailable.insert(action)
            }
        }
        #if DEBUG
        AppLog.write("setup paired=\(client != nil) screen=\(CGPreflightScreenCaptureAccess()) ax=\(AXIsProcessTrusted()) shortcuts=\(4 - unavailable.count)")
        #endif
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows {
            let point = NSEvent.mouseLocation
            let screen = NSScreen.screens.first { $0.frame.contains(point) }
            let top = screen.map { NSPoint(x: point.x, y: max(point.y, $0.visibleFrame.minY + 420)) }
            statusItem.menu?.popUp(positioning: nil, at: top ?? point, in: nil)
        }
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    private func capture(_ action: Shortcut) {
        let start = ContinuousClock.now
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        let trace = Trace(id: UUID().uuidString, start: start)
        trace.log("shortcut action=\(action.rawValue)")
        guard let client else { trace.log("unpaired"); return }
        guard let target = WindowTarget.focused() else { trace.log("no.window"); return }
        guard let mode = action.mode(browser: target.browser, selected: SettingsStore.mode) else {
            trace.log("no.mode")
            return
        }
        let press = Press(id: trace.id, at: now, sequence: SettingsStore.sequence(at: now),
                          requested: mode, newProblem: action == .newProblem)
        let budget = SettingsStore.budget
        let visible = SettingsStore.visible
        trace.log("press seq=\(press.sequence) action=\(action.rawValue) mode=\(mode.rawValue) budget=\(budget)")
        Task.detached(priority: .userInitiated) { () async -> Void in
            async let destination = press.newProblem ? nil : try client.destination()
            guard let source = await CaptureEngine.capture(press, from: target, start: start,
                                                            budget: budget, visible: visible) else { return }
            do {
                let request = press.submission(source, selected: try await destination)
                trace.log("submit")
                try await client.submit(request)
                trace.log("receipt")
            } catch {
                trace.log("delivery.failed code=\((error as NSError).code)")
            }
        }
    }

    private func item(_ title: String, _ action: Selector? = nil, tag: Int = 0) -> NSMenuItem {
        let entry = NSMenuItem(title: title, action: action, keyEquivalent: "")
        entry.target = self
        entry.tag = tag
        entry.isEnabled = action != nil
        return entry
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        menu.addItem(item(SettingsStore.mode == nil ? "Choose a browser capture mode" : "Browser capture mode"))
        for (index, mode) in InputMode.allCases.enumerated() {
            let entry = item(mode.title, #selector(selectMode), tag: index)
            entry.state = SettingsStore.mode == mode ? .on : .off
            menu.addItem(entry)
        }
        menu.addItem(.separator())
        for action in Shortcut.allCases {
            let combo = SettingsStore.shortcut(action)
            let label = action.title + "    " + combo.displayString + (unavailable.contains(action) ? " (unavailable)" : "")
            let submenu = NSMenu(title: action.title)
            submenu.addItem(item("Record shortcut…", #selector(recordShortcut), tag: action.rawValue))
            submenu.addItem(item("Reset to \(SettingsStore.standard(action).displayString)", #selector(resetShortcut), tag: action.rawValue))
            let entry = item(label)
            entry.isEnabled = true
            entry.submenu = submenu
            menu.addItem(entry)
        }
        menu.addItem(.separator())
        menu.addItem(item(client == nil ? "Pair with RCA…" : "Pair another RCA…", #selector(pair)))
        if let client {
            menu.addItem(item("Forget \(client.endpoint.host ?? "RCA")", #selector(forget)))
        }
        menu.addItem(AXIsProcessTrusted() ? item("Accessibility granted") : item("Grant Accessibility…", #selector(accessibility)))
        menu.addItem(CGPreflightScreenCaptureAccess() ? item("Screen Recording granted") : item("Grant Screen Recording…", #selector(screenRecording)))
        menu.addItem(.separator())
        let login = item("Start at Login", #selector(toggleLogin))
        login.state = SMAppService.mainApp.status == .enabled ? .on : .off
        menu.addItem(login)
        menu.addItem(item("Quit CMLA", #selector(quit)))
    }

    @objc private func selectMode(_ sender: NSMenuItem) {
        SettingsStore.mode = InputMode.allCases[sender.tag]
    }

    @objc private func recordShortcut(_ sender: NSMenuItem) {
        guard recorder == nil, let action = Shortcut(rawValue: sender.tag) else { return }
        recorder = ShortcutRecorderWindowController(
            initial: SettingsStore.shortcut(action),
            onRecord: { [weak self] in self?.configure(action, $0) },
            onClose: { [weak self] in self?.recorder = nil }
        )
        recorder?.present()
    }

    private func configure(_ action: Shortcut, _ combo: KeyCombo) {
        if SettingsStore.shortcut(action) == combo && !unavailable.contains(action) { return }
        guard !Shortcut.allCases.contains(where: { $0 != action && SettingsStore.shortcut($0) == combo }),
              HotKeyManager.shared.register(action, combo: combo) else {
            Toast.show("Shortcut unavailable", isError: true)
            return
        }
        unavailable.remove(action)
        SettingsStore.save(combo, for: action)
    }

    @objc private func resetShortcut(_ sender: NSMenuItem) {
        guard let action = Shortcut(rawValue: sender.tag) else { return }
        configure(action, SettingsStore.standard(action))
    }

    @objc private func accessibility() { AXTextExtractor.requestAccess() }
    @objc private func screenRecording() { _ = CGRequestScreenCaptureAccess() }

    @objc private func pair() {
        guard settings == nil else { return }
        settings = ServerSettingsWindowController { [weak self] in
            self?.settings = nil
            self?.client = KeychainStore.load()
        }
        settings?.present()
    }

    @objc private func forget() {
        do {
            try KeychainStore.save(nil)
            client = nil
        } catch { Toast.show("Could not remove pairing", isError: true) }
    }

    @objc private func toggleLogin() {
        let service = SMAppService.mainApp
        do {
            if service.status == .enabled { try service.unregister() }
            else { try service.register() }
        } catch { Toast.show("Could not change Start at Login", isError: true) }
    }

    @objc private func quit() { NSApp.terminate(nil) }
}
