import AppKit
import Carbon
import IOKit.hidsystem

func plainKey(_ code: UInt16) -> String {
    // Translate the physical key using the current layout with the trigger modifiers removed.
    let source = TISCopyCurrentKeyboardLayoutInputSource().takeRetainedValue()
    guard let raw = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) else { return "" }
    let data = Unmanaged<CFData>.fromOpaque(raw).takeUnretainedValue()
    guard let bytes = CFDataGetBytePtr(data) else { return "" }
    var dead: UInt32 = 0
    var length = 0
    var chars = [UniChar](repeating: 0, count: 8)
    let status = UCKeyTranslate(UnsafeRawPointer(bytes).assumingMemoryBound(to: UCKeyboardLayout.self),
                                code, UInt16(kUCKeyActionDown), 0, UInt32(LMGetKbdType()),
                                OptionBits(kUCKeyTranslateNoDeadKeysMask), &dead, 8, &length, &chars)
    guard status == noErr else { return "" }
    let s = String(utf16CodeUnits: chars, count: length)
    return s.unicodeScalars.allSatisfy { !CharacterSet.controlCharacters.contains($0) && $0.value < 0xF700 } ? s : ""
}

final class Keyboard {
    var tap: CFMachPort?
    var swallowed = Set<UInt16>()
    var onFlags: (Bool) -> Void = { _ in }
    var acceptsUnmodifiedKeys: () -> Bool = { false }
    var onKey: (UInt16) -> Bool = { _ in false }
    var onDisable: () -> Void = {}
    static let chord: CGEventFlags = [.maskCommand, .maskShift, .maskAlternate]

    static let left = CGEventFlags(rawValue: UInt64(NX_DEVICELALTKEYMASK))
    static let right = CGEventFlags(rawValue: UInt64(NX_DEVICERALTKEYMASK))
    static let both: CGEventFlags = [.maskAlternate, left, right]
    var useBoth = false

    func start() -> Bool {
        if let tap { CGEvent.tapEnable(tap: tap, enable: true); return true }
        let mask = [CGEventType.flagsChanged, .keyDown, .keyUp].reduce(CGEventMask(0)) { $0 | (1 << $1.rawValue) }
        guard let port = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap,
                    options: .defaultTap, eventsOfInterest: mask, callback: { _, type, event, context in
            let keyboard = Unmanaged<Keyboard>.fromOpaque(context!).takeUnretainedValue()
            return keyboard.handle(type, event) ? nil : Unmanaged.passUnretained(event)
        }, userInfo: Unmanaged.passUnretained(self).toOpaque()) else { return false }
        tap = port
        let source = CFMachPortCreateRunLoopSource(nil, port, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        return true
    }

    func handle(_ type: CGEventType, _ event: CGEvent) -> Bool {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            onDisable()
            swallowed.removeAll()
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return false
        }
        let held = event.flags.contains(useBoth ? Self.both : Self.chord)
        if type == .flagsChanged {
            onFlags(held)
            return false
        }
        let code = UInt16(truncatingIfNeeded: event.getIntegerValueField(.keyboardEventKeycode))
        if type == .keyUp { return swallowed.remove(code) != nil }
        let capture = held || acceptsUnmodifiedKeys()
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 && swallowed.contains(code) {
            if capture { _ = onKey(code) }
            return true
        }
        if capture, onKey(code) {
            swallowed.insert(code)
            return true
        }
        swallowed.remove(code)
        return false
    }
}
