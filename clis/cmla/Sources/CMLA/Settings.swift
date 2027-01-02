import Carbon.HIToolbox
import Foundation

enum SettingsStore {
    private static let defaults = UserDefaults.standard

    static var autoPairPaused: Bool {
        get { defaults.bool(forKey: "autoPairPaused") }
        set { defaults.set(newValue, forKey: "autoPairPaused") }
    }

    static var hideMenuBar: Bool {
        get { defaults.bool(forKey: "hideMenuBar") }
        set { defaults.set(newValue, forKey: "hideMenuBar") }
    }

    static var mode: InputMode {
        get { InputMode(preference: defaults.string(forKey: "captureMode")) }
        set { defaults.set(newValue.rawValue, forKey: "captureMode") }
    }

    private static func key(_ action: Shortcut) -> String {
        action == .configured ? "shortcutCombo" : "shortcutCombo\(action.rawValue)"
    }

    static func standard(_ action: Shortcut) -> KeyCombo {
        let code: Int
        switch action {
        case .configured: return .default
        case .screenshot: code = kVK_ANSI_D
        case .ax: code = kVK_ANSI_A
        case .newProblem: code = kVK_ANSI_N
        }
        return KeyCombo(keyCode: UInt32(code), modifiers: KeyCombo.default.modifiers)
    }

    static func shortcut(_ action: Shortcut) -> KeyCombo {
        guard let data = defaults.data(forKey: key(action)),
              let combo = try? JSONDecoder().decode(KeyCombo.self, from: data) else { return standard(action) }
        return combo
    }

    static func save(_ combo: KeyCombo, for action: Shortcut) {
        defaults.set(try? JSONEncoder().encode(combo), forKey: key(action))
    }

    static func sequence(at time: Int64) -> Int64 {
        let next = max(time, Int64(defaults.integer(forKey: "lastSequence")) + 1)
        defaults.set(next, forKey: "lastSequence")
        return next
    }

    static var budget: Int {
        #if DEBUG
        let value = defaults.integer(forKey: "benchmarkDeadline")
        if (1...3000).contains(value) { return value }
        #endif
        return 1000
    }

    static var visible: Bool {
        #if DEBUG
        return defaults.bool(forKey: "benchmarkVisible")
        #else
        return false
        #endif
    }
}
