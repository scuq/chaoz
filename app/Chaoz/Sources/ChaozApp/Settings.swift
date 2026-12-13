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
    /// The font of the text: Lexend by default (F071, ADR-045).
    var font: ReadingFont = .lexend
    /// 16 points with a line height of 1.5 in a column of 72 characters (F072).
    var fontSize: Double = 16
    var lineHeight: Double = 1.5
    /// Characters; nil uses the full width, the default since F090. Before, a centered column of
    /// 72 characters was the default (F022).
    var lineWidth: Int? = nil
    var hidesMarkdown = false
    /// The done notes of tasks show (F091).
    var showsDoneNotes = false
    /// The format bar of a text note shows (F096).
    var showsFormatBar = true
    /// The two global keys of quick capture (F010); nil is a removed key.
    var captureKeys: [Shortcut?] = Shortcut.captureDefaults

    static func load(_ d: UserDefaults = .standard) -> AppSettings {
        var s = AppSettings()
        s.theme = Theme(rawValue: d.string(forKey: "theme") ?? "") ?? .dark
        s.font = ReadingFont(rawValue: d.string(forKey: "noteFont") ?? "") ?? .lexend
        // Before version 3 each save stored the old default Atkinson: it becomes Lexend once (ADR-045).
        if d.integer(forKey: "settingsVersion") < 3 && s.font == .atkinson { s.font = .lexend }
        if d.object(forKey: "fontSize") != nil { s.fontSize = d.double(forKey: "fontSize") }
        if d.object(forKey: "lineHeight") != nil { s.lineHeight = d.double(forKey: "lineHeight") }
        if d.object(forKey: "lineWidth") != nil { s.lineWidth = d.integer(forKey: "lineWidth") > 0 ? d.integer(forKey: "lineWidth") : nil }
        // Before F090 each save stored the old default of 72: it becomes the full width once.
        if d.integer(forKey: "settingsVersion") < 2 && s.lineWidth == 72 { s.lineWidth = nil }
        s.hidesMarkdown = d.bool(forKey: "hidesMarkdown")
        s.showsDoneNotes = d.bool(forKey: "showsDoneNotes")
        if d.object(forKey: "showsFormatBar") != nil { s.showsFormatBar = d.bool(forKey: "showsFormatBar") }
        if let data = d.data(forKey: "captureKeys"),
           let keys = try? JSONDecoder().decode([Shortcut?].self, from: data), keys.count == 2 {
            s.captureKeys = keys
        }
        return s
    }

    func save(_ d: UserDefaults = .standard) {
        d.set(theme.rawValue, forKey: "theme")
        d.set(font.rawValue, forKey: "noteFont")
        d.set(fontSize, forKey: "fontSize")
        d.set(lineHeight, forKey: "lineHeight")
        d.set(lineWidth ?? 0, forKey: "lineWidth")
        d.set(3, forKey: "settingsVersion")
        d.set(hidesMarkdown, forKey: "hidesMarkdown")
        d.set(showsDoneNotes, forKey: "showsDoneNotes")
        d.set(showsFormatBar, forKey: "showsFormatBar")
        d.set(try? JSONEncoder().encode(captureKeys), forKey: "captureKeys")
    }

    var reading: ReadingSettings {
        ReadingSettings(font: font, fontSize: fontSize, lineHeight: lineHeight, lineWidth: lineWidth, hidesMarkdown: hidesMarkdown, showsDoneNotes: showsDoneNotes, showsFormatBar: showsFormatBar)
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
    /// A key field records a key: the global keys must not act meanwhile.
    var onRecording: ((Bool) -> Void)?
    let window: NSWindow
    private let captureFields = [ShortcutField(), ShortcutField()]
    private let theme = NSPopUpButton()
    private let font = NSPopUpButton()
    private let size = NSSlider(value: 16, minValue: 11, maxValue: 28, target: nil, action: nil)
    private let sizeLabel = NSTextField(labelWithString: "")
    private let height = NSSlider(value: 1.4, minValue: 1.0, maxValue: 2.0, target: nil, action: nil)
    private let heightLabel = NSTextField(labelWithString: "")
    private let width = NSSlider(value: 72, minValue: 40, maxValue: 120, target: nil, action: nil)
    private let widthLabel = NSTextField(labelWithString: "")
    private let fullWidth = NSButton(checkboxWithTitle: "Use the full width", target: nil, action: nil)
    private let hide = NSButton(checkboxWithTitle: "Hide outside the line of the cursor", target: nil, action: nil)
    private let reset = NSButton(title: "Reset Text to Defaults", target: nil, action: nil)

    init(settings: AppSettings, account: NSView? = nil, endpoints: NSView? = nil) {
        self.settings = settings
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 520, height: 260),
                          styleMask: [.titled, .closable], backing: .buffered, defer: true)
        super.init()
        window.title = "Settings"
        window.isReleasedWhenClosed = false
        theme.addItems(withTitles: AppSettings.Theme.allCases.map(\.title))
        font.addItems(withTitles: ReadingFont.allCases.map(\.title))
        for c in [theme, font, size, height, width, fullWidth, hide, reset] as [NSControl] {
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
            [label("Font"), font, NSGridCell.emptyContentView],
            [label("Font size"), size, sizeLabel],
            [label("Line height"), height, heightLabel],
            [label("Line width"), width, widthLabel],
            [NSGridCell.emptyContentView, fullWidth, NSGridCell.emptyContentView],
            [NSGridCell.emptyContentView, reset, NSGridCell.emptyContentView],
            [label("Markdown"), hide, NSGridCell.emptyContentView],
            [label("Quick capture"), captureRow(), NSGridCell.emptyContentView],
        ] + (account.map { [[label("Account"), $0, NSGridCell.emptyContentView]] } ?? [])
          + (endpoints.map { [[label("AI Endpoints"), $0, NSGridCell.emptyContentView]] } ?? []))
        grid.column(at: 0).xPlacement = .trailing
        grid.rowSpacing = 6
        grid.columnSpacing = 10
        grid.column(at: 1).width = 300
        grid.translatesAutoresizingMaskIntoConstraints = false
        let content = NSView()
        content.addSubview(grid)
        NSLayoutConstraint.activate([
            grid.topAnchor.constraint(equalTo: content.topAnchor, constant: 12),
            grid.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 12),
            grid.trailingAnchor.constraint(lessThanOrEqualTo: content.trailingAnchor, constant: -12),
            grid.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: -12),
        ])
        window.contentView = content
        refresh()
        // The window has the size of the grid, so no row gets extra space.
        window.setContentSize(content.fittingSize)
    }

    private func label(_ s: String) -> NSTextField { NSTextField(labelWithString: s) }

    /// The two global keys that open a new note from any app.
    private func captureRow() -> NSView {
        for (i, f) in captureFields.enumerated() {
            f.onChange = { [weak self] key in
                guard let self else { return }
                var s = self.settings
                s.captureKeys[i] = key
                self.settings = s
            }
            f.onRecording = { [weak self] on in self?.onRecording?(on) }
        }
        let row = NSStackView(views: captureFields)
        row.spacing = 12
        return row
    }

    func show() {
        if !window.isVisible { window.center() }
        window.makeKeyAndOrderFront(nil)
    }

    private func refresh() {
        theme.selectItem(at: AppSettings.Theme.allCases.firstIndex(of: settings.theme) ?? 0)
        font.selectItem(at: ReadingFont.allCases.firstIndex(of: settings.font) ?? 0)
        size.doubleValue = settings.fontSize
        sizeLabel.stringValue = "\(Int(settings.fontSize)) pt"
        height.doubleValue = settings.lineHeight
        heightLabel.stringValue = String(format: "%.2f", settings.lineHeight)
        width.doubleValue = Double(settings.lineWidth ?? 72)
        width.isEnabled = settings.lineWidth != nil
        widthLabel.stringValue = settings.lineWidth.map { "\($0) characters" } ?? "full"
        fullWidth.state = settings.lineWidth == nil ? .on : .off
        hide.state = settings.hidesMarkdown ? .on : .off
        for (i, f) in captureFields.enumerated() {
            f.shortcut = settings.captureKeys[i]
            f.isRefused = GlobalKeys.shared.refused.contains(i)
        }
    }

    @objc private func changed(_ sender: NSControl) {
        var s = settings
        switch sender {
        case theme: s.theme = AppSettings.Theme.allCases[max(0, theme.indexOfSelectedItem)]
        case font: s.font = ReadingFont.allCases[max(0, font.indexOfSelectedItem)]
        case size: s.fontSize = size.doubleValue.rounded()
        case height: s.lineHeight = (height.doubleValue * 20).rounded() / 20
        case width: s.lineWidth = Int(width.doubleValue.rounded())
        case fullWidth: s.lineWidth = fullWidth.state == .on ? nil : Int(width.doubleValue.rounded())
        case hide: s.hidesMarkdown = hide.state == .on
        case reset:
            // The font, its size, the line height, and the width; the theme and the keys stay.
            let d = AppSettings()
            (s.font, s.fontSize, s.lineHeight, s.lineWidth) = (d.font, d.fontSize, d.lineHeight, d.lineWidth)
        default: break
        }
        settings = s
    }
}
