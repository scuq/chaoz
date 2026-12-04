import AppKit
import Carbon.HIToolbox

/// A key with its modifiers, for a global key of the system (F010).
struct Shortcut: Equatable, Codable, Sendable {
    /// The virtual key code (kVK_...).
    var keyCode: UInt32
    /// Carbon modifiers: cmdKey, optionKey, controlKey, shiftKey.
    var modifiers: UInt32
    /// The name of the key, for example "Space", "F4", or "K".
    var key: String

    /// Control-Option-Space and F4. On a keyboard with media keys, F4 is fn-F4.
    static let captureDefaults: [Shortcut?] = [
        Shortcut(keyCode: UInt32(kVK_Space), modifiers: UInt32(controlKey | optionKey), key: "Space"),
        Shortcut(keyCode: UInt32(kVK_F4), modifiers: 0, key: "F4"),
    ]

    static let names: [Int: String] = [
        kVK_Space: "Space", kVK_Return: "↩", kVK_Tab: "⇥", kVK_Delete: "⌫", kVK_Escape: "⎋",
        kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_DownArrow: "↓", kVK_UpArrow: "↑",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6",
        kVK_F7: "F7", kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12",
        kVK_F13: "F13", kVK_F14: "F14", kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17",
        kVK_F18: "F18", kVK_F19: "F19", kVK_F20: "F20",
    ]

    /// The shortcut of a key press, nil if the key alone cannot be a global key.
    init?(event: NSEvent) {
        let code = Int(event.keyCode)
        let key = Self.names[code] ?? (event.charactersIgnoringModifiers ?? "").uppercased()
        guard !key.isEmpty else { return nil }
        self.init(keyCode: UInt32(code), modifiers: Self.carbon(event.modifierFlags), key: key)
        guard isValid else { return nil }
    }

    init(keyCode: UInt32, modifiers: UInt32, key: String) {
        self.keyCode = keyCode
        self.modifiers = modifiers
        self.key = key
    }

    var isFunctionKey: Bool { key.count >= 2 && key.hasPrefix("F") && Int(key.dropFirst()) != nil }

    /// A function key, or a key with Command, Control, or Option: a key alone would stop typing.
    var isValid: Bool { isFunctionKey || modifiers & UInt32(cmdKey | controlKey | optionKey) != 0 }

    /// For example "⌃⌥Space" or "F4".
    var label: String {
        var s = ""
        if modifiers & UInt32(controlKey) != 0 { s += "⌃" }
        if modifiers & UInt32(optionKey) != 0 { s += "⌥" }
        if modifiers & UInt32(shiftKey) != 0 { s += "⇧" }
        if modifiers & UInt32(cmdKey) != 0 { s += "⌘" }
        return s + key
    }

    static func carbon(_ f: NSEvent.ModifierFlags) -> UInt32 {
        var m = 0
        if f.contains(.command) { m |= cmdKey }
        if f.contains(.option) { m |= optionKey }
        if f.contains(.control) { m |= controlKey }
        if f.contains(.shift) { m |= shiftKey }
        return UInt32(m)
    }
}

/// The global keys of the app. The Carbon hot keys work in the App Sandbox and need no
/// Accessibility permission (ADR-016).
@MainActor
final class GlobalKeys {
    static let shared = GlobalKeys()
    /// Called on the main thread with the index of the key that was pressed.
    var onPress: ((Int) -> Void)?
    /// The indexes of the keys that macOS refused, for example because a different app has them.
    private(set) var refused: Set<Int> = []
    private var refs: [EventHotKeyRef] = []
    private var handler: EventHandlerRef?
    private var keys: [Shortcut?] = []

    /// Replaces the registered keys. Returns false if macOS refused a key.
    @discardableResult
    func register(_ keys: [Shortcut?]) -> Bool {
        self.keys = keys
        return resume()
    }

    /// Releases the keys, for example while the settings record a new key.
    func suspend() {
        for r in refs { UnregisterEventHotKey(r) }
        refs = []
    }

    /// Registers the keys again after `suspend`.
    @discardableResult
    func resume() -> Bool {
        suspend()
        installHandler()
        refused = []
        for (i, k) in keys.enumerated() {
            guard let k else { continue }
            var ref: EventHotKeyRef?
            let id = EventHotKeyID(signature: OSType(0x6368_7A30), id: UInt32(i)) // "chz0"
            if RegisterEventHotKey(k.keyCode, k.modifiers, id, GetApplicationEventTarget(), 0, &ref) == noErr, let ref {
                refs.append(ref)
            } else {
                refused.insert(i)
            }
        }
        return refused.isEmpty
    }

    private func installHandler() {
        guard handler == nil else { return }
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
            var id = EventHotKeyID()
            GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID),
                              nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
            let index = Int(id.id)
            DispatchQueue.main.async { MainActor.assumeIsolated { GlobalKeys.shared.onPress?(index) } }
            return noErr
        }, 1, &spec, nil, &handler)
    }
}

/// A field of the settings that records a global key: click it, then press the keys. Escape
/// stops the recording; the button with the cross removes the key.
@MainActor
final class ShortcutField: NSView {
    var shortcut: Shortcut? { didSet { update() } }
    var onChange: ((Shortcut?) -> Void)?
    /// The field records a key: the global keys must not act meanwhile.
    var onRecording: ((Bool) -> Void)?
    /// macOS refused the key.
    var isRefused = false { didSet { update() } }
    private let recorder = RecorderButton()
    private let clear = NSButton()

    init() {
        super.init(frame: .zero)
        recorder.bezelStyle = .push
        recorder.target = self
        recorder.action = #selector(startRecording)
        recorder.onKey = { [weak self] s in self?.recorded(s) }
        recorder.onEnd = { [weak self] in self?.stopRecording() }
        recorder.widthAnchor.constraint(equalToConstant: 112).isActive = true
        clear.image = NSImage(systemSymbolName: "xmark.circle.fill", accessibilityDescription: "Remove the key")
        clear.isBordered = false
        clear.target = self
        clear.action = #selector(remove)
        clear.setContentCompressionResistancePriority(.required, for: .horizontal)
        let row = NSStackView(views: [recorder, clear])
        row.spacing = 4
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: leadingAnchor),
            row.trailingAnchor.constraint(equalTo: trailingAnchor),
            row.topAnchor.constraint(equalTo: topAnchor),
            row.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        update()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    private func update() {
        if recorder.isRecording {
            recorder.title = "Type the keys…"
        } else {
            recorder.title = (shortcut?.label ?? "None") + (isRefused ? "  (in use)" : "")
        }
        clear.isHidden = shortcut == nil
    }

    @objc private func startRecording() {
        recorder.isRecording = true
        onRecording?(true)
        window?.makeFirstResponder(recorder)
        update()
    }

    private func stopRecording() {
        guard recorder.isRecording else { return }
        recorder.isRecording = false
        onRecording?(false)
        update()
    }

    private func recorded(_ s: Shortcut) {
        shortcut = s
        stopRecording()
        window?.makeFirstResponder(nil)
        onChange?(s)
    }

    @objc private func remove() {
        shortcut = nil
        onChange?(nil)
    }
}

/// The button of a ShortcutField. While it records, it takes each key press.
final class RecorderButton: NSButton {
    var isRecording = false
    var onKey: ((Shortcut) -> Void)?
    var onEnd: (() -> Void)?

    override var acceptsFirstResponder: Bool { isRecording }

    override func keyDown(with event: NSEvent) {
        guard isRecording else { return super.keyDown(with: event) }
        take(event)
    }

    /// Keys with Command come here first; while the button records, the menus do not get them.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard isRecording, window?.firstResponder === self else { return super.performKeyEquivalent(with: event) }
        take(event)
        return true
    }

    private func take(_ event: NSEvent) {
        if Int(event.keyCode) == kVK_Escape, Shortcut.carbon(event.modifierFlags) == 0 {
            window?.makeFirstResponder(nil)
            return
        }
        if let s = Shortcut(event: event) { onKey?(s) } else { NSSound.beep() }
    }

    override func resignFirstResponder() -> Bool {
        let ok = super.resignFirstResponder()
        if ok { onEnd?() }
        return ok
    }
}
