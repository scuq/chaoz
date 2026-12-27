import AppKit
import ChaozShared

/// The colors of the app interface: the noir themes of ADR-018, from NoirPalette of ChaozShared.
/// Each color follows the appearance of the view that draws it.
@MainActor
enum Noir {
    static func srgb(_ hex: UInt32) -> NSColor {
        let c = NoirPalette.rgb(hex)
        return NSColor(srgbRed: c.red, green: c.green, blue: c.blue, alpha: 1)
    }

    static let background = pair(NoirPalette.background)
    static let panel = pair(NoirPalette.panel)
    static let sidebar = pair(NoirPalette.sidebar)
    static let selectedRow = pair(NoirPalette.selectedRow)
    static let text = pair(NoirPalette.text)
    static let secondaryText = pair(NoirPalette.secondaryText)
    static let bloodRed = pair(NoirPalette.bloodRed)

    static func pair(_ p: NoirPalette.Pair) -> NSColor { pair(light: srgb(p.light), dark: srgb(p.dark)) }

    static func pair(light: NSColor, dark: NSColor) -> NSColor {
        NSColor(name: nil) { a in a.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light }
    }
}

/// A view that fills itself with one color, for example over the vibrancy of the sidebar.
final class FillView: NSView {
    var color: NSColor { didSet { needsDisplay = true } }

    init(_ color: NSColor) {
        self.color = color
        super.init(frame: .zero)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func draw(_ dirtyRect: NSRect) {
        color.setFill()
        dirtyRect.fill()
    }
}

/// A row of a list: when selected, a lighter gray with a bar of Blood Red at the leading edge.
/// The text keeps the colors of the theme.
final class NoirRowView: NSTableRowView {
    /// Draws a thin line under the row, as in the note list (F023).
    var separator = false

    override var interiorBackgroundStyle: NSView.BackgroundStyle { .normal }

    override func drawBackground(in dirtyRect: NSRect) {
        super.drawBackground(in: dirtyRect)
        guard separator, !isSelected else { return }
        // The gray of a selected row: no new color (ADR-018).
        Noir.selectedRow.setFill()
        NSRect(x: 18, y: bounds.maxY - 1, width: bounds.width - 30, height: 1).fill()
    }

    override func drawSelection(in dirtyRect: NSRect) {
        let r = bounds.insetBy(dx: 6, dy: 2)
        Noir.selectedRow.setFill()
        NSBezierPath(roundedRect: r, xRadius: 6, yRadius: 6).fill()
        Noir.bloodRed.setFill()
        NSRect(x: r.minX, y: r.minY + 8, width: 3, height: r.height - 16).fill()
    }
}
