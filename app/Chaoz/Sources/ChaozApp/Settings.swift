import AppKit
import ChaozEditor

/// The settings of the app, kept in the user defaults (principle 6).
struct AppSettings: Equatable {
    enum Theme: String, CaseIterable {
        case system, light, dark
        var title: String { rawValue.capitalized }
    }

    /// Dark is the default: Midnight, of ADR-018.
    var theme: Theme = .dark
    var fontSize: Double = 16
    var lineHeight: Double = 1.4
    /// Characters; nil uses the full width.
    var lineWidth: Int? = 72
    var hidesMarkdown = false

    static func load(_ d: UserDefaults = .standard) -> AppSettings {
        var s = AppSettings()
        s.theme = Theme(rawValue: d.string(forKey: "theme") ?? "") ?? .dark
        if d.object(forKey: "fontSize") != nil { s.fontSize = d.double(forKey: "fontSize") }
        if d.object(forKey: "lineHeight") != nil { s.lineHeight = d.double(forKey: "lineHeight") }
        if d.object(forKey: "lineWidth") != nil { s.lineWidth = d.integer(forKey: "lineWidth") > 0 ? d.integer(forKey: "lineWidth") : nil }
        s.hidesMarkdown = d.bool(forKey: "hidesMarkdown")
        return s
    }

    func save(_ d: UserDefaults = .standard) {
        d.set(theme.rawValue, forKey: "theme")
        d.set(fontSize, forKey: "fontSize")
        d.set(lineHeight, forKey: "lineHeight")
        d.set(lineWidth ?? 0, forKey: "lineWidth")
        d.set(hidesMarkdown, forKey: "hidesMarkdown")
    }

    var reading: ReadingSettings {
        ReadingSettings(fontSize: fontSize, lineHeight: lineHeight, lineWidth: lineWidth, hidesMarkdown: hidesMarkdown)
    }

    /// The appearance of the whole app; nil follows the system.
    var appearance: NSAppearance? {
        switch theme {
        case .system: nil
        case .light: NSAppearance(named: .aqua)
        case .dark: NSAppearance(named: .darkAqua)
        }
    }
}

/// The settings window (Command-,). Each change applies at once.
@MainActor
final class SettingsWindow: NSObject, NSWindowDelegate {
    var settings: AppSettings {
        didSet {
            guard settings != oldValue else { return }
            settings.save()
            onChange?(settings)
            refresh()
        }
    }
    var onChange: ((AppSettings) -> Void)?
    let window: NSWindow
    private let theme = NSPopUpButton()
    private let size = NSSlider(value: 16, minValue: 11, maxValue: 28, target: nil, action: nil)
    private let sizeLabel = NSTextField(labelWithString: "")
    private let height = NSSlider(value: 1.4, minValue: 1.0, maxValue: 2.0, target: nil, action: nil)
    private let heightLabel = NSTextField(labelWithString: "")
    private let width = NSSlider(value: 72, minValue: 40, maxValue: 120, target: nil, action: nil)
    private let widthLabel = NSTextField(labelWithString: "")
    private let fullWidth = NSButton(checkboxWithTitle: "Use the full width", target: nil, action: nil)
    private let hide = NSButton(checkboxWithTitle: "Hide outside the line of the cursor", target: nil, action: nil)

    init(settings: AppSettings) {
        self.settings = settings
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 520, height: 260),
                          styleMask: [.titled, .closable], backing: .buffered, defer: true)
        super.init()
        window.title = "Settings"
        window.isReleasedWhenClosed = false
        theme.addItems(withTitles: AppSettings.Theme.allCases.map(\.title))
        for c in [theme, size, height, width, fullWidth, hide] as [NSControl] {
            c.target = self
            c.action = #selector(changed)
        }
        size.numberOfTickMarks = 18
        size.allowsTickMarkValuesOnly = true
        for l in [sizeLabel, heightLabel, widthLabel] {
            l.font = .monospacedDigitSystemFont(ofSize: 12, weight: .regular)
            l.textColor = .secondaryLabelColor
        }
        let grid = NSGridView(views: [
            [label("Theme"), theme, NSGridCell.emptyContentView],
            [label("Font size"), size, sizeLabel],
            [label("Line height"), height, heightLabel],
            [label("Line width"), width, widthLabel],
            [NSGridCell.emptyContentView, fullWidth, NSGridCell.emptyContentView],
            [label("Markdown"), hide, NSGridCell.emptyContentView],
        ])
        grid.column(at: 0).xPlacement = .trailing
        grid.rowSpacing = 12
        grid.columnSpacing = 10
        grid.column(at: 1).width = 300
        grid.translatesAutoresizingMaskIntoConstraints = false
        let content = NSView()
        content.addSubview(grid)
        NSLayoutConstraint.activate([
            grid.topAnchor.constraint(equalTo: content.topAnchor, constant: 20),
            grid.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 20),
            grid.trailingAnchor.constraint(lessThanOrEqualTo: content.trailingAnchor, constant: -20),
            grid.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: -20),
        ])
        window.contentView = content
        refresh()
        // The window has the size of the grid, so no row gets extra space.
        window.setContentSize(content.fittingSize)
    }

    private func label(_ s: String) -> NSTextField { NSTextField(labelWithString: s) }

    func show() {
        if !window.isVisible { window.center() }
        window.makeKeyAndOrderFront(nil)
    }

    private func refresh() {
        theme.selectItem(at: AppSettings.Theme.allCases.firstIndex(of: settings.theme) ?? 0)
        size.doubleValue = settings.fontSize
        sizeLabel.stringValue = "\(Int(settings.fontSize)) pt"
        height.doubleValue = settings.lineHeight
        heightLabel.stringValue = String(format: "%.2f", settings.lineHeight)
        width.doubleValue = Double(settings.lineWidth ?? 72)
        width.isEnabled = settings.lineWidth != nil
        widthLabel.stringValue = settings.lineWidth.map { "\($0) characters" } ?? "full"
        fullWidth.state = settings.lineWidth == nil ? .on : .off
        hide.state = settings.hidesMarkdown ? .on : .off
    }

    @objc private func changed(_ sender: NSControl) {
        var s = settings
        switch sender {
        case theme: s.theme = AppSettings.Theme.allCases[max(0, theme.indexOfSelectedItem)]
        case size: s.fontSize = size.doubleValue.rounded()
        case height: s.lineHeight = (height.doubleValue * 20).rounded() / 20
        case width: s.lineWidth = Int(width.doubleValue.rounded())
        case fullWidth: s.lineWidth = fullWidth.state == .on ? nil : Int(width.doubleValue.rounded())
        case hide: s.hidesMarkdown = hide.state == .on
        default: break
        }
        settings = s
    }
}
