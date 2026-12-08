import AppKit

/// The colors of the app interface: the noir themes of ADR-018. Each color follows the
/// appearance of the view that draws it.
@MainActor
enum Noir {
    static func srgb(_ hex: UInt32) -> NSColor {
        NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }

    /// The background of the editor and the window: Paper / Pitch Black.
    static let background = pair(light: srgb(0xFAF9F6), dark: srgb(0x080808))
    /// The palette and other panels: Canvas / Graphite.
    static let panel = pair(light: srgb(0xF4F3EF), dark: srgb(0x171717))
    /// The sidebar: Sidebar / Graphite.
    static let sidebar = pair(light: srgb(0xEAE9E5), dark: srgb(0x171717))
    /// A selected row.
    static let selectedRow = pair(light: srgb(0xDCDBD6), dark: srgb(0x292929))
    /// Black Ink / Paper.
    static let text = pair(light: srgb(0x141414), dark: srgb(0xD4D4D4))
    /// Small secondary text in lists. Ash on dark; on light, Ash has too little contrast, so a mix
    /// of Ash and Black Ink.
    static let secondaryText = pair(light: srgb(0x55544F), dark: srgb(0x808080))
    /// The one accent.
    static let bloodRed = pair(light: srgb(0xC91C2B), dark: srgb(0xE52232))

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
