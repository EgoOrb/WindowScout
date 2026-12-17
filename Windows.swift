import AppKit
import ApplicationServices

func attribute<T>(_ element: AXUIElement, _ key: String) -> T? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &value) == .success else { return nil }
    return value as? T
}

struct Target {
    let app: NSRunningApplication
    let element: AXUIElement
    let name: String
    let title: String
    let minimized: Bool

    static func collect(_ apps: [NSRunningApplication]) -> [Target] {
        var items = [Target]()
        for app in apps where !app.isTerminated {
            let ax = AXUIElementCreateApplication(app.processIdentifier)
            AXUIElementSetMessagingTimeout(ax, 0.16)
            guard let windows: [AXUIElement] = attribute(ax, kAXWindowsAttribute) else { continue }
            let name = app.localizedName ?? "Application"
            for w in windows {
                AXUIElementSetMessagingTimeout(w, 0.12)
                let role: String = attribute(w, kAXSubroleAttribute) ?? ""
                if [kAXFloatingWindowSubrole, kAXSystemFloatingWindowSubrole].contains(role) { continue }
                let title: String = attribute(w, kAXTitleAttribute) ?? ""
                items.append(Target(app: app, element: w, name: name, title: title.isEmpty ? name : title,
                                    minimized: attribute(w, kAXMinimizedAttribute) ?? false))
            }
        }
        return items
    }

    func focus() {
        guard !app.isTerminated else { NSSound.beep(); return }
        AXUIElementSetMessagingTimeout(element, 0.4)
        if app.isHidden { app.unhide() }
        if minimized { AXUIElementSetAttributeValue(element, kAXMinimizedAttribute as CFString, kCFBooleanFalse) }
        func raise() -> AXError {
            AXUIElementSetAttributeValue(element, kAXMainAttribute as CFString, kCFBooleanTrue)
            return AXUIElementPerformAction(element, kAXRaiseAction as CFString)
        }
        _ = raise()
        if #available(macOS 14, *) {
            NSApp.yieldActivation(to: app)
            app.activate(options: [])
        } else { app.activate(options: [.activateIgnoringOtherApps]) }
        if raise() != .success { NSSound.beep() }
    }
}
