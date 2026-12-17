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
    let optionItem = NSMenuItem(title: "Use Both Option Keys", action: #selector(changeShortcut), keyEquivalent: "")
    var ready = false

    @objc func changeShortcut() {
        cancel()
        state = Session()
        keyboard.useBoth.toggle()
        UserDefaults.standard.set(keyboard.useBoth, forKey: "bothOption")
        updateShortcut()
    }

    func updateShortcut() {
        optionItem.state = keyboard.useBoth ? .on : .off
        overlay.view.shortcut = keyboard.useBoth ? "⌥ + ⌥" : "⌘ ⇧ ⌥"
        status.button?.toolTip = "WindowScout  •  Hold " + overlay.view.shortcut
        checkPermission()
    }
    var focus: (Target) -> Void = { $0.focus() }

    func applicationDidFinishLaunching(_ notification: Notification) {
        status = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        status.button?.image = NSImage(systemSymbolName: "macwindow", accessibilityDescription: "WindowScout")
            ?? NSImage(systemSymbolName: "magnifyingglass", accessibilityDescription: "WindowScout")
        UserDefaults.standard.register(defaults: ["bothOption": true])
        keyboard.useBoth = UserDefaults.standard.bool(forKey: "bothOption")
        let menu = NSMenu()
        menu.addItem(info)
        optionItem.target = self
        menu.addItem(optionItem)
        menu.addItem(withTitle: "Open Accessibility Settings…", action: #selector(settings), keyEquivalent: "").target = self
        menu.addItem(.separator())
        menu.addItem(withTitle: "Quit WindowScout", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        status.menu = menu
        connect()
        updateShortcut()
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
            if let tap = keyboard.tap { CGEvent.tapEnable(tap: tap, enable: false) }
            ready = false
        }
        if trusted && !ready { ready = keyboard.start() }
        info.title = ready ? "Hold " + overlay.view.shortcut + " to find a window" :
            (trusted ? "Keyboard unavailable · reopen WindowScout" : "Accessibility permission needed")
    }

    func connect() {
        keyboard.onFlags = { [weak self] held in self?.flags(held) }
        keyboard.onKey = { [weak self] code in self?.key(code) ?? false }
        keyboard.onDisable = { [weak self] in self?.cancel(); self?.state = Session() }
    }

    func flags(_ held: Bool) {
        guard state.flags(held) else { return }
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
        if state.active { render() }
        else if ProcessInfo.processInfo.systemUptime <= pendingUntil { commit() }
    }

    func commit() {
        guard matches.indices.contains(state.selection) else { return }
        let target = matches[state.selection]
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
        switch Int(code) {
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
