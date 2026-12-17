#if TESTING
import AppKit
import Carbon

func runTests(_ scout: Scout) {
    precondition(Search.rank(["Safari Café", "Music", "Finder"], query: "cafe sfr") == [0])
    precondition(Search.rank(["Calendar", "Calculator"], query: "zzz").isEmpty)
    let suite = "WindowScout.tests." + UUID().uuidString
    scout.defaults = UserDefaults(suiteName: suite)!
    defer { scout.defaults.removePersistentDomain(forName: suite) }
    scout.configureSettings()
    precondition(scout.keyboard.useBoth && !scout.toggle)
    func select(_ choice: Scout.Choice) {
        let item = scout.preferences.items.first { $0.action != nil && $0.tag == choice.rawValue }!
        scout.selectSetting(item)
        precondition(item.state == .on && scout.preferences.items.filter { $0.state == .on }.count == 2)
    }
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
        select(both ? .both : .chord)
        select(.spring)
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
    for both in [true, false] {
        select(both ? .both : .chord)
        select(.toggle)
        precondition(scout.toggle && scout.keyboard.useBoth == both && scout.overlay.view.toggle)
        let trigger = both ? Keyboard.both : Keyboard.chord
        func tap() { flags(trigger); flags(trigger); flags([]) }
        chosen = []
        tap()
        precondition(scout.state.active)
        scout.receive(data, token: scout.generation)
        key(kVK_ANSI_B)
        key(kVK_DownArrow)
        key(kVK_Return)
        flush()
        precondition(chosen == ["Better"] && !scout.state.active)
        let ordinary = CGEvent(keyboardEventSource: nil, virtualKey: UInt16(kVK_ANSI_B), keyDown: true)!
        ordinary.flags = []
        precondition(!scout.keyboard.handle(.keyDown, ordinary))
        precondition(!scout.keyboard.handle(.keyUp, ordinary))
        tap()
        let stale = scout.generation
        key(kVK_ANSI_B)
        key(kVK_Return)
        tap()
        scout.receive(data, token: stale)
        flush()
        precondition(!scout.state.active && chosen.count == 1)
        tap()
        key(kVK_Escape)
        precondition(!scout.state.active)
        tap()
        key(kVK_ANSI_B)
        key(kVK_ANSI_KeypadEnter)
        scout.receive(data, token: scout.generation)
        flush()
        precondition(chosen == ["Better","Beta"] && !scout.state.active)
        tap()
        let old = scout.generation
        select(.spring)
        scout.receive(data, token: old)
        precondition(!scout.state.active && scout.matches.isEmpty)
        select(.toggle)
    }
    let relaunched = Scout()
    relaunched.defaults = UserDefaults(suiteName: suite)!
    relaunched.configureSettings()
    precondition(relaunched.toggle && !relaunched.keyboard.useBoth)
    if NSScreen.screens.isEmpty { print("Skipped onscreen visibility check") }
    print("Passed both shortcuts in both modes, menu choices, saved preferences, navigation, cancellation and delayed results")
}
#endif
