import Carbon.HIToolbox

final class HotKeyManager {
    static let shared = HotKeyManager()
    private static let signature: OSType = 0x434D4C41
    private var refs = [Shortcut: EventHotKeyRef]()
    private var handlerRef: EventHandlerRef?
    var onPress: ((Shortcut) -> Void)?

    private init() {
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let callback: EventHandlerUPP = { _, event, _ -> OSStatus in
            var key = EventHotKeyID()
            let status = GetEventParameter(event, EventParamName(kEventParamDirectObject),
                                           EventParamType(typeEventHotKeyID), nil,
                                           MemoryLayout<EventHotKeyID>.size, nil, &key)
            guard status == noErr, key.signature == HotKeyManager.signature,
                  let action = Shortcut(rawValue: Int(key.id)) else { return OSStatus(eventNotHandledErr) }
            HotKeyManager.shared.onPress?(action)
            return noErr
        }
        InstallEventHandler(GetApplicationEventTarget(), callback, 1, &spec, nil, &handlerRef)
    }

    func register(_ action: Shortcut, combo: KeyCombo) -> Bool {
        var ref: EventHotKeyRef?
        let key = EventHotKeyID(signature: Self.signature, id: UInt32(action.rawValue))
        guard RegisterEventHotKey(combo.keyCode, combo.modifiers, key, GetApplicationEventTarget(), 0, &ref) == noErr,
              let ref else { return false }
        if let original = refs[action] { UnregisterEventHotKey(original) }
        refs[action] = ref
        return true
    }
}
