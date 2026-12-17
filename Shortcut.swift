import AppKit
import Carbon

struct Shortcut: Codable, Equatable {
    static let mask: CGEventFlags = [.maskControl, .maskAlternate, .maskShift, .maskCommand]
    let modifiers: UInt64
    let key: UInt16?

    init(_ flags: CGEventFlags, key: UInt16? = nil) {
        modifiers = flags.intersection(Self.mask).rawValue
        self.key = key
    }

    var flags: CGEventFlags { CGEventFlags(rawValue: modifiers) }
    var valid: Bool {
        modifiers == flags.intersection(Self.mask).rawValue &&
        (key != nil || flags.rawValue.nonzeroBitCount >= 2) &&
        !(key == UInt16(kVK_Escape) && modifiers == 0)
    }

    var label: String {
        var text = ""
        if flags.contains(.maskControl) { text += "⌃" }
        if flags.contains(.maskAlternate) { text += "⌥" }
        if flags.contains(.maskShift) { text += "⇧" }
        if flags.contains(.maskCommand) { text += "⌘" }
        guard let key else { return text }
        let names = [kVK_Space:"Space", kVK_Return:"↩", kVK_Tab:"⇥", kVK_Delete:"⌫",
                     kVK_Escape:"Esc", kVK_LeftArrow:"←", kVK_RightArrow:"→", kVK_UpArrow:"↑",
                     kVK_DownArrow:"↓", kVK_ForwardDelete:"⌦", kVK_Home:"Home", kVK_End:"End",
                     kVK_PageUp:"PgUp", kVK_PageDown:"PgDn", kVK_ANSI_KeypadEnter:"⌤"]
        if let name = names[Int(key)] { return text + name }
        let functionKeys = [kVK_F1,kVK_F2,kVK_F3,kVK_F4,kVK_F5,kVK_F6,kVK_F7,kVK_F8,kVK_F9,kVK_F10,
                            kVK_F11,kVK_F12,kVK_F13,kVK_F14,kVK_F15,kVK_F16,kVK_F17,kVK_F18,kVK_F19,kVK_F20]
        if let index = functionKeys.firstIndex(of: Int(key)) { return text + "F\(index + 1)" }
        let name = plainKey(key).uppercased()
        return text + (name.isEmpty ? "Key \(key)" : name)
    }
}

struct ShortcutRecorder {
    var candidate: Shortcut?
    private var locked = false
    private var previous: CGEventFlags = []

    mutating func update(_ flags: CGEventFlags, key: UInt16? = nil) {
        let next = Shortcut(flags, key: key)
        defer { previous = next.flags }
        if key != nil {
            candidate = next
            locked = true
        } else if next.modifiers == 0 {
            locked = false
        } else if !locked {
            if previous.isStrictSuperset(of: next.flags) {
                locked = true
            } else {
                candidate = next
            }
        }
    }
}

func recordShortcut() -> Shortcut? {
    let alert = NSAlert()
    alert.messageText = "Record a shortcut"
    alert.informativeText = "Press a key combination or hold two or more modifiers together. Choose an unused shortcut. WindowScout will intercept it in every app."
    let save = alert.addButton(withTitle: "Save")
    save.keyEquivalent = ""
    save.isEnabled = false
    alert.addButton(withTitle: "Cancel")
    let preview = NSTextField(labelWithString: "Press shortcut…")
    preview.frame = NSRect(x: 0, y: 0, width: 300, height: 40)
    preview.font = .systemFont(ofSize: 22, weight: .medium)
    preview.alignment = .center
    alert.accessoryView = preview
    var recorder = ShortcutRecorder()
    let monitor = NSEvent.addLocalMonitorForEvents(matching: [.flagsChanged, .keyDown]) { event in
        guard alert.window.isKeyWindow else { return event }
        let flags = CGEventFlags(rawValue: UInt64(event.modifierFlags.rawValue))
        if event.type == .keyDown {
            if Int(event.keyCode) == kVK_Escape && flags.intersection(Shortcut.mask).isEmpty {
                NSApp.abortModal()
                return nil
            }
            if event.isARepeat { return nil }
        }
        recorder.update(flags, key: event.type == .keyDown ? event.keyCode : nil)
        if let option = recorder.candidate {
            preview.stringValue = option.label
            save.isEnabled = option.valid
            alert.informativeText = option.modifiers == 0 && option.key != nil
                ? "This key alone will trigger search in every app. You won’t be able to type it normally. Add modifiers to avoid conflicts."
                : "Press another combination to replace this one. Click Save to use it, or press Escape to cancel."
        }
        return nil
    }
    defer { if let monitor { NSEvent.removeMonitor(monitor) } }
    NSApp.activate(ignoringOtherApps: true)
    guard alert.runModal() == .alertFirstButtonReturn, recorder.candidate?.valid == true else { return nil }
    return recorder.candidate
}
