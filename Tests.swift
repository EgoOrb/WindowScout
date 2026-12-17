#if TESTING
import AppKit
import Carbon

func runTests(_ scout: Scout) {
    precondition(Search.rank(["Safari Café", "Music", "Finder"], query: "cafe sfr") == [0])
    precondition(Search.rank(["Calendar", "Calculator"], query: "zzz").isEmpty)
    scout.connect()
    var chosen = [String]()
    scout.focus = { chosen.append($0.title) }
    let data = ["Alpha", "Beta", "Better"].map {
        Target(app: NSRunningApplication.current, element: AXUIElementCreateApplication(getpid()),
               name: "Demo", title: $0, minimized: false)
    }
    var current: CGEventFlags = []
    func flags(_ value: CGEventFlags) {
        let e = CGEvent(source: nil)!
        current = value
        e.flags = value
        _ = scout.keyboard.handle(.flagsChanged, e)
    }
    func key(_ code: Int) {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: UInt16(code), keyDown: true)!
        e.flags = current
        precondition(scout.keyboard.handle(.keyDown, e))
        precondition(scout.keyboard.handle(.keyUp, e))
    }
    func flush() { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05)) }
    let left: CGEventFlags = [.maskAlternate, Keyboard.left]
    let right: CGEventFlags = [.maskAlternate, Keyboard.right]
    for (both, first, last) in [(false, CGEventFlags.maskCommand, CGEventFlags.maskShift), (true, left, right), (true, right, left)] {
        chosen = []
        scout.keyboard.useBoth = both
        let trigger = both ? Keyboard.both : Keyboard.chord
        flags(both ? Keyboard.chord : Keyboard.both)
        precondition(!scout.state.active)
        flags(first)
        precondition(!scout.state.active)
        flags(trigger)
        precondition(scout.state.active)
        scout.receive(data, token: scout.generation)
        if !NSScreen.screens.isEmpty { precondition(scout.overlay.panel.isVisible) }
        key(kVK_ANSI_B)
        flags(trigger)
        precondition(scout.matches.count == 2)
        key(kVK_Delete)
        key(kVK_UpArrow)
        precondition(scout.state.selection == 2)
        flags(last)
        precondition(!scout.state.active && !scout.overlay.panel.isVisible)
        flags([])
        flush()
        precondition(chosen == ["Better"])
        flags(trigger)
        key(kVK_Escape)
        flags(trigger)
        precondition(!scout.state.active)
        flags([])
        flush()
        precondition(chosen.count == 1)
        flags(trigger)
        key(kVK_ANSI_B)
        flags(first)
        scout.receive(data, token: scout.generation)
        flags([])
        flush()
        precondition(chosen == ["Better", "Beta"])
    }
    if NSScreen.screens.isEmpty { print("Skipped onscreen visibility check") }
    print("Passed original chord, both Option press and release orders, filtering, cancellation and early release")
}
#endif
