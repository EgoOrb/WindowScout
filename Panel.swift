import AppKit

final class SearchView: NSView {
    override var isFlipped: Bool { true }
    var toggle = false
    var shortcut = "⌥ + ⌥"
    var query = ""
    var rows = [Target]()
    var selected = 0
    var loading = false
    func label(_ string: String, _ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ size: CGFloat,
               _ color: NSColor, _ weight: NSFont.Weight = .regular) {
        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingTail
        (string as NSString).draw(in: NSRect(x: x, y: y, width: width, height: size + 6),
                                 withAttributes: [.font: NSFont.systemFont(ofSize: size, weight: weight),
                                                   .foregroundColor: color, .paragraphStyle: style])
    }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.windowBackgroundColor.setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 19, yRadius: 19).fill()
        NSImage(systemSymbolName: "magnifyingglass", accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 22, weight: .medium))?
            .draw(in: NSRect(x: 22, y: 21, width: 24, height: 24))
        label(query.isEmpty ? "Find a window" : String(query.suffix(32)), 60, 17, 365, 24,
              query.isEmpty ? .secondaryLabelColor : .labelColor)
        let width = min(135, ceil((shortcut as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 15, weight: .medium)]).width) + 2)
        label(shortcut, 558 - width, 24, width, 15, .secondaryLabelColor, .medium)
        NSColor.separatorColor.setFill()
        NSRect(x: 18, y: 66, width: 544, height: 1).fill()
        if rows.isEmpty {
            label(loading ? "Looking for windows…" : "No matching windows", 24, 92, 500, 15, .secondaryLabelColor)
        }
        for (i, row) in rows.enumerated() {
            let y = CGFloat(75 + i * 54)
            let chosen = i == selected
            if chosen {
                NSColor.controlAccentColor.setFill()
                NSBezierPath(roundedRect: NSRect(x: 10, y: y, width: 560, height: 52), xRadius: 10, yRadius: 10).fill()
            }
            row.app.icon?.draw(in: NSRect(x: 23, y: y+8, width: 36, height: 36), from: .zero,
                               operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
            label(row.title, 72, y+6, 480, 15, chosen ? .alternateSelectedControlTextColor : .labelColor, .medium)
            label(row.name + (row.minimized ? "  ·  Minimized" : ""), 72, y+27, 480, 12,
                  chosen ? .alternateSelectedControlTextColor.withAlphaComponent(0.85) : .secondaryLabelColor)
        }
        label("↑ ↓  Select       Esc  Cancel", 22, bounds.height-29, 270, 12, .secondaryLabelColor)
        label(toggle ? "Return to switch" : "Release keys to switch", 425, bounds.height-29, 150, 12, .secondaryLabelColor)
    }
}

final class Overlay {
    let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    let view = SearchView()
    init() {
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.level = .popUpMenu
        panel.hidesOnDeactivate = false
        panel.ignoresMouseEvents = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient, .ignoresCycle]
        panel.contentView = view
    }
    func show(_ state: Session, _ matches: [Target], loading: Bool) {
        guard let screen = NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }) ?? NSScreen.main else { return }
        let area = screen.visibleFrame
        let limit = max(1, min(7, Int((area.height - 130) / 54)))
        let start = max(0, min(state.selection - limit/2, matches.count - limit))
        view.query = state.query
        view.rows = Array(matches.dropFirst(start).prefix(limit))
        view.selected = state.selection - start
        view.loading = loading
        let height = CGFloat(114 + 54 * max(1, view.rows.count))
        let top = min(area.maxY, max(area.minY + height, area.midY + 190))
        panel.setFrame(NSRect(x: floor(area.midX - 290), y: floor(top - height), width: 580, height: height), display: true)
        view.needsDisplay = true
        panel.orderFrontRegardless()
    }
}
