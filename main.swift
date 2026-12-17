import AppKit
import Carbon

final class Scout: NSObject, NSApplicationDelegate {
    let keyboard = Keyboard()
    let overlay = Overlay()
    let queue = DispatchQueue(label: "windowscout.scan", qos: .userInitiated)
    var state = Session()
    var windows = [Target]()
    var matches = [Target]()
    var loading = false
    var generation = 0
    var pendingUntil: TimeInterval = 0
    var status: NSStatusItem!
    let info = NSMenuItem()
    var ready = false
    var defaults = UserDefaults.standard
    var toggle = false
    let preferences = NSMenu(title: "Settings")
    enum Choice: Int { case both, chord, spring, toggle }

    func configureSettings() {
        defaults.register(defaults: ["bothOption": true, "toggleMode": false])
        keyboard.useBoth = defaults.bool(forKey: "bothOption")
        toggle = defaults.bool(forKey: "toggleMode")
        func add(_ title: String, _ choice: Choice) {
            let item = preferences.addItem(withTitle: title, action: #selector(selectSetting(_:)), keyEquivalent: "")
            item.target = self
            item.tag = choice.rawValue
        }
        preferences.addItem(NSMenuItem(title: "Shortcut", action: nil, keyEquivalent: ""))
        add("Both Option Keys  ⌥ + ⌥", .both)
        add("Command + Shift + Option  ⌘⇧⌥", .chord)
        preferences.addItem(.separator())
        preferences.addItem(NSMenuItem(title: "Behavior", action: nil, keyEquivalent: ""))
        add("Spring-Loaded", .spring)
        add("Toggle", .toggle)
        updateSettings()
    }

    @objc func selectSetting(_ sender: NSMenuItem) {
        guard let choice = Choice(rawValue: sender.tag) else { return }
        cancel()
        state = Session()
        switch choice {
        case .both, .chord:
            keyboard.useBoth = choice == .both
            defaults.set(keyboard.useBoth, forKey: "bothOption")
        case .spring, .toggle:
            toggle = choice == .toggle
            defaults.set(toggle, forKey: "toggleMode")
        }
        updateSettings()
    }

    var hint: String { (toggle ? "Tap " : "Hold ") + overlay.view.shortcut + " to find a window" }

    func updateSettings() {
        for item in preferences.items where item.action != nil {
            let selected = item.tag == (keyboard.useBoth ? Choice.both : .chord).rawValue ||
                item.tag == (toggle ? Choice.toggle : .spring).rawValue
            item.state = selected ? .on : .off
        }
        overlay.view.shortcut = keyboard.useBoth ? "⌥ + ⌥" : "⌘ ⇧ ⌥"
        overlay.view.toggle = toggle
        status?.button?.toolTip = "WindowScout  •  " + hint
        if ready { info.title = hint }
    }

    var focus: (Target) -> Void = { $0.focus() }

    func applicationDidFinishLaunching(_ notification: Notification) {
        status = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        status.button?.image = NSImage(systemSymbolName: "macwindow", accessibilityDescription: "WindowScout")
            ?? NSImage(systemSymbolName: "magnifyingglass", accessibilityDescription: "WindowScout")
        configureSettings()
        let menu = NSMenu()
        menu.addItem(info)
        menu.addItem(withTitle: "Settings", action: nil, keyEquivalent: "").submenu = preferences
        menu.addItem(withTitle: "Open Accessibility Settings…", action: #selector(settings), keyEquivalent: "").target = self
        menu.addItem(.separator())
        menu.addItem(withTitle: "Quit WindowScout", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        status.menu = menu
        connect()
        checkPermission()
        Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in self?.checkPermission() }
        if !ready {
            if !AXIsProcessTrusted() {
                let prompt = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
                _ = AXIsProcessTrustedWithOptions([prompt: true] as CFDictionary)
                return
            }
            let alert = NSAlert()
            alert.messageText = "WindowScout couldn’t start keyboard monitoring"
            alert.informativeText = "Accessibility is enabled. Quit other copies of WindowScout, then reopen WindowScout. If needed, remove and re-add only WindowScout in Accessibility settings."
            alert.addButton(withTitle: "Open Settings")
            alert.addButton(withTitle: "Later")
            NSApp.activate(ignoringOtherApps: true)
            if alert.runModal() == .alertFirstButtonReturn { settings() }
        }
    }

    @objc func settings() {
        NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!)
    }

    func checkPermission() {
        let trusted = AXIsProcessTrusted()
        if !trusted && ready {
            cancel()
            state = Session()
            if let tap = keyboard.tap { CGEvent.tapEnable(tap: tap, enable: false) }
            ready = false
        }
        if trusted && !ready { ready = keyboard.start() }
        info.title = ready ? hint :
            (trusted ? "Keyboard unavailable · reopen WindowScout" : "Accessibility permission needed")
    }

    func connect() {
        keyboard.onFlags = { [weak self] held in self?.flags(held) }
        keyboard.acceptsUnmodifiedKeys = { [weak self] in
            guard let self else { return false }
            return self.toggle && self.state.active
        }
        keyboard.onKey = { [weak self] code in self?.key(code) ?? false }
        keyboard.onDisable = { [weak self] in self?.cancel(); self?.state = Session() }
    }

    func flags(_ held: Bool) {
        guard state.flags(held, toggle: toggle) else { return }
        if toggle && !state.active {
            cancel()
            return
        }
        if !held {
            overlay.panel.orderOut(nil)
            if loading {
                if state.query.isEmpty { generation += 1; loading = false }
                else { pendingUntil = ProcessInfo.processInfo.systemUptime + 1 }
            } else { commit() }
            return
        }
        generation += 1
        let token = generation
        pendingUntil = 0
        loading = true
        windows = []
        matches = []
        DispatchQueue.main.async { [weak self] in
            guard let self, self.generation == token, self.loading else { return }
            self.render()
            let space = NSWorkspace.shared
            let front = space.frontmostApplication
            let apps = space.runningApplications.filter { $0.activationPolicy == .regular }
            let ordered = apps.filter { $0 == front } + apps.filter { $0 != front }
            self.queue.async {
                let list = Target.collect(ordered)
                DispatchQueue.main.async { self.receive(list, token: token) }
            }
        }
    }

    func receive(_ list: [Target], token: Int) {
        guard generation == token, loading else { return }
        loading = false
        windows = list
        filter()
        if ProcessInfo.processInfo.systemUptime <= pendingUntil { commit() }
        if state.active { render() }
    }

    func commit() {
        guard matches.indices.contains(state.selection) else { return }
        let target = matches[state.selection]
        if toggle { cancel() }
        let token = generation
        DispatchQueue.main.async { [weak self] in
            guard let self, token == self.generation else { return }
            self.focus(target)
        }
    }

    func cancel() {
        generation += 1
        state.cancel()
        loading = false
        pendingUntil = 0
        matches = []
        windows = []
        overlay.panel.orderOut(nil)
    }

    func filter() {
        matches = Search.rank(windows.map { $0.name + " " + $0.title }, query: state.query).map { windows[$0] }
        state.selection = 0
    }

    func render() {
        if state.active { overlay.show(state, matches, loading: loading) }
    }

    func key(_ code: UInt16) -> Bool {
        guard state.active else { return state.cancelled }
        pendingUntil = 0
        switch Int(code) {
        case kVK_Return, kVK_ANSI_KeypadEnter:
            if toggle {
                if loading { pendingUntil = ProcessInfo.processInfo.systemUptime + 1 }
                else { commit() }
            }
            return true
        case kVK_Escape: cancel(); return true
        case kVK_UpArrow: state.move(-1, count: matches.count)
        case kVK_DownArrow, kVK_Tab: state.move(1, count: matches.count)
        default:
            if Int(code) == kVK_Delete {
                if !state.query.isEmpty { state.query.removeLast() }
            } else if state.query.count < 128 { state.query += plainKey(code) }
            filter()
        }
        DispatchQueue.main.async { [weak self] in self?.render() }
        return true
    }
}

let application = NSApplication.shared
application.setActivationPolicy(.accessory)
let scout = Scout()
#if TESTING
runTests(scout)
#else
application.delegate = scout
application.run()
#endif
