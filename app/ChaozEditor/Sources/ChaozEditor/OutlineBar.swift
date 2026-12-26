#if os(iOS)
import UIKit
import WebKit

// The view of WebEditor on iOS (F110, ADR-048): the web view, and under it the bar of outline
// commands that a touch keyboard has no keys for. The bar sits on the top edge of the keyboard
// (keyboardLayoutGuide), or on the bottom edge of the safe area when no keyboard shows. It shows
// only while the page shows an outline: a text note has the format bar of the page.

/// The web view and the outline bar of one WebEditor.
@MainActor
final class EditorContainer: UIView {
    let bar: OutlineBar
    private let webView: WKWebView
    private var webToKeyboard: NSLayoutConstraint!
    private var webToBar: NSLayoutConstraint!

    /// True while the bar shows: the web view ends on its top edge.
    var showsBar = false {
        didSet {
            guard showsBar != oldValue else { return }
            bar.isHidden = !showsBar
            webToKeyboard.isActive = !showsBar
            webToBar.isActive = showsBar
        }
    }

    init(editor: WebEditor) {
        webView = editor.webView
        bar = OutlineBar { [weak editor] name in editor?.outlineCommand(name) }
        super.init(frame: CGRect(x: 0, y: 0, width: 600, height: 400))
        webView.translatesAutoresizingMaskIntoConstraints = false
        bar.translatesAutoresizingMaskIntoConstraints = false
        bar.isHidden = true
        addSubview(webView)
        addSubview(bar)
        keyboardLayoutGuide.followsUndockedKeyboard = true
        webToKeyboard = webView.bottomAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor)
        webToBar = webView.bottomAnchor.constraint(equalTo: bar.topAnchor)
        NSLayoutConstraint.activate([
            webView.topAnchor.constraint(equalTo: topAnchor),
            webView.leadingAnchor.constraint(equalTo: leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: trailingAnchor),
            webToKeyboard,
            bar.leadingAnchor.constraint(equalTo: leadingAnchor),
            bar.trailingAnchor.constraint(equalTo: trailingAnchor),
            bar.bottomAnchor.constraint(equalTo: keyboardLayoutGuide.topAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }
}

/// The buttons of the outline commands of web/app/src/lib/outlinekeys.js.
@MainActor
final class OutlineBar: UIView {
    /// The command name, the symbol, and the label for VoiceOver.
    static let commands: [(name: String, symbol: String, label: String)] = [
        ("outdent", "decrease.indent", "Outdent"),
        ("indent", "increase.indent", "Indent"),
        ("moveUp", "arrow.up", "Move Up"),
        ("moveDown", "arrow.down", "Move Down"),
        ("toggleDone", "checkmark.square", "Check"),
        ("collapse", "chevron.up", "Collapse"),
        ("expand", "chevron.down", "Expand"),
    ]

    private let run: (String) -> Void
    private let stack = UIStackView()
    private let rule = UIView()

    init(run: @escaping (String) -> Void) {
        self.run = run
        super.init(frame: .zero)
        stack.axis = .horizontal
        stack.distribution = .fillEqually
        stack.translatesAutoresizingMaskIntoConstraints = false
        rule.translatesAutoresizingMaskIntoConstraints = false
        for c in Self.commands {
            let b = UIButton(type: .system)
            b.setImage(UIImage(systemName: c.symbol), for: .normal)
            b.accessibilityLabel = c.label
            b.accessibilityIdentifier = "outline." + c.name
            let name = c.name
            b.addAction(UIAction { [weak self] _ in self?.run(name) }, for: .touchUpInside)
            stack.addArrangedSubview(b)
        }
        addSubview(stack)
        addSubview(rule)
        NSLayoutConstraint.activate([
            rule.topAnchor.constraint(equalTo: topAnchor),
            rule.leadingAnchor.constraint(equalTo: leadingAnchor),
            rule.trailingAnchor.constraint(equalTo: trailingAnchor),
            rule.heightAnchor.constraint(equalToConstant: 1 / max(1, traitCollection.displayScale)),
            stack.topAnchor.constraint(equalTo: topAnchor),
            stack.bottomAnchor.constraint(equalTo: bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor),
            // The minimum touch target of the Human Interface Guidelines.
            heightAnchor.constraint(equalToConstant: 44),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// The button of a command, for the tests.
    func button(_ name: String) -> UIButton? {
        stack.arrangedSubviews.first { $0.accessibilityIdentifier == "outline." + name } as? UIButton
    }

    /// The colors of the editor theme.
    func apply(_ theme: EditorTheme) {
        func color(_ c: EditorColor) -> UIColor { UIColor(red: c.red, green: c.green, blue: c.blue, alpha: c.alpha) }
        backgroundColor = color(theme.background)
        tintColor = color(theme.text)
        rule.backgroundColor = color(theme.syntax)
    }
}
#endif
