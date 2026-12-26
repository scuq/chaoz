#if os(macOS)
import AppKit
/// The view of the platform: NSView on macOS, UIView on iOS (ADR-048).
public typealias PlatformView = NSView
#else
import UIKit
/// The view of the platform: NSView on macOS, UIView on iOS (ADR-048).
public typealias PlatformView = UIView
#endif

// The boundary of the editor. The rest of the app uses only the types in this file. The engine
// is WebEditor: the editor of the web client in a WKWebView (ADR-041).
// A different engine replaces only the code behind `NoteEditor`, and it must pass the same tests.

/// A change of the text, in UTF-16 units: replace `delete` units at `at` with `insert`.
/// It is the same as `TextChange.splice` of the core, so the app saves it with no conversion.
public struct TextSplice: Equatable, Sendable {
    public var at: Int
    public var delete: Int
    public var insert: String

    public init(at: Int, delete: Int, insert: String) {
        self.at = at
        self.delete = delete
        self.insert = insert
    }
}

/// A selection in UTF-16 units. A length of 0 is the cursor.
public struct EditorSelection: Equatable, Sendable {
    public var location: Int
    public var length: Int

    public init(location: Int, length: Int = 0) {
        self.location = location
        self.length = length
    }

    public init(_ r: NSRange) { self.init(location: r.location, length: r.length) }
    public var range: NSRange { NSRange(location: location, length: length) }
}

/// The top or the bottom edge of the text.
public enum EditorEdge: Sendable { case top, bottom }

/// Keys that the owner of the editor can take.
public enum EditorKey: Sendable { case returnKey, backspaceAtStart, tab, shiftTab, escape }

/// The editor commands. Each one is one step of undo.
public enum EditorCommand: Equatable, Sendable {
    case bold, italic, code, strikethrough, link
    /// A heading of level 1 to 6 on each selected line; the same level again or 0 removes it.
    case heading(Int)
    /// Makes each selected line a task, or a task a normal line again.
    case task
    /// Changes an open task to done and a done task to open.
    case toggleDone
    /// Marks the task done and puts the cursor at the end of its done note, a new one with the
    /// date and time (F091).
    case doneNote
    case quote, bulletList
    /// A table of two columns under the line of the cursor, with the first header cell selected.
    case table
    case undo, redo
}

/// Input as the user gives it, for the tests and the benchmarks of the protocol.
public enum EditorInput: Sendable {
    case type(String)
    case returnKey, backspace, tab, shiftTab, escape, up, down
}

/// A color in sRGB, so that the theme has no type of one engine.
public struct EditorColor: Equatable, Sendable {
    public var red, green, blue, alpha: Double

    public init(_ red: Double, _ green: Double, _ blue: Double, _ alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    public init(gray: Double, alpha: Double = 1) { self.init(gray, gray, gray, alpha) }
}

/// The colors and fonts of the editor: the noir themes of ADR-018, grayscale with one accent.
public struct EditorTheme: Equatable, Sendable {
    /// The font family for text. If it cannot load, the editor uses SF Pro.
    public var textFamily: String
    /// The font family for code. If it cannot load, the editor uses SF Mono.
    public var monoFamily: String
    public var background: EditorColor
    public var text: EditorColor
    /// Quotes, code blocks, and done tasks.
    public var secondary: EditorColor
    /// The Markdown characters.
    public var syntax: EditorColor
    /// Links, tags, task marks, and the cursor.
    public var accent: EditorColor
    /// The background of selected text, and so of a match opened from a search.
    public var selection: EditorColor

    public init(textFamily: String, monoFamily: String, background: EditorColor, text: EditorColor,
                secondary: EditorColor, syntax: EditorColor, accent: EditorColor,
                selection: EditorColor = EditorColor(0.910, 0.773, 0.278, 0.45)) {
        self.textFamily = textFamily
        self.monoFamily = monoFamily
        self.background = background
        self.text = text
        self.secondary = secondary
        self.syntax = syntax
        self.accent = accent
        self.selection = selection
    }

    /// Daylight Noir (ADR-018): Paper #FAF9F6, Black Ink #141414 text, Ash #777672 secondary text,
    /// #A9A8A3 marks, Blood Red #C91C2B, found text on Highlight #F1E5B4.
    public static let light = EditorTheme(
        textFamily: "IBM Plex Sans", monoFamily: "IBM Plex Mono",
        background: EditorColor(0.980, 0.976, 0.965), text: EditorColor(gray: 0.078),
        secondary: EditorColor(0.467, 0.463, 0.447), syntax: EditorColor(0.663, 0.659, 0.639),
        accent: EditorColor(0.788, 0.110, 0.169), selection: EditorColor(0.945, 0.898, 0.706))

    /// Midnight (ADR-018, ADR-043): Pitch Black #080808, Soft Gray #D4D4D4 text, Ash #808080 secondary text,
    /// #4A4A4A marks, Blood Red #E52232, found text on Noir Yellow #E8C547 at 35%.
    public static let dark = EditorTheme(
        textFamily: "IBM Plex Sans", monoFamily: "IBM Plex Mono",
        background: EditorColor(gray: 0.031), text: EditorColor(gray: 0.831),
        secondary: EditorColor(gray: 0.502), syntax: EditorColor(gray: 0.29),
        accent: EditorColor(0.898, 0.133, 0.196), selection: EditorColor(0.910, 0.773, 0.278, 0.35))
}

/// The reading settings of principle 6.
/// The font of the text of notes and outlines (F071).
public enum ReadingFont: String, CaseIterable, Sendable {
    case lexend, atkinson, plex, system, serif

    public var title: String {
        switch self {
        case .lexend: "Lexend"
        case .atkinson: "Atkinson Hyperlegible"
        case .plex: "IBM Plex Sans"
        case .system: "System"
        case .serif: "Serif"
        }
    }

    /// The CSS font stack, as FONTS of web/app/src/lib/settings.js.
    public var css: String {
        switch self {
        case .lexend: #""Lexend", system-ui, sans-serif"#
        case .atkinson: #""Atkinson Hyperlegible Next", system-ui, sans-serif"#
        case .plex: #""IBM Plex Sans", system-ui, sans-serif"#
        case .system: #"-apple-system, system-ui, "Segoe UI", Roboto, sans-serif"#
        case .serif: #"ui-serif, "New York", "Iowan Old Style", Georgia, serif"#
        }
    }
}

public struct ReadingSettings: Equatable, Sendable {
    /// The font of the text.
    public var font: ReadingFont
    /// The size of the text font in points.
    public var fontSize: Double
    /// The line height as a multiple of the font size.
    public var lineHeight: Double
    /// The maximum line width in characters; nil uses the full width.
    public var lineWidth: Int?
    /// Hides the marks of bold, italic, code, links, and headings outside the line of the cursor.
    public var hidesMarkdown: Bool
    /// Shows the done notes of the tasks (F091); else a mark after each task stands for them.
    public var showsDoneNotes: Bool
    /// Shows the bar of the common commands at the bottom of a text note (F096).
    public var showsFormatBar: Bool

    public init(font: ReadingFont = .lexend, fontSize: Double = 16, lineHeight: Double = 1.4, lineWidth: Int? = nil, hidesMarkdown: Bool = false, showsDoneNotes: Bool = false, showsFormatBar: Bool = true) {
        self.font = font
        self.fontSize = fontSize
        self.lineHeight = lineHeight
        self.lineWidth = lineWidth
        self.hidesMarkdown = hidesMarkdown
        self.showsDoneNotes = showsDoneNotes
        self.showsFormatBar = showsFormatBar
    }
}

/// The owner of an editor: the note window.
@MainActor
public protocol NoteEditorDelegate: AnyObject {
    /// The text changed. Take the changes with `takeChanges()` and save them in the background.
    func editorTextDidChange(_ editor: any NoteEditor)
    /// The cursor tries to leave at an edge. `x` is its horizontal position in the text.
    /// Return true if the owner moved the focus; false keeps the default behaviour.
    func editor(_ editor: any NoteEditor, leaveAt edge: EditorEdge, x: Double) -> Bool
    /// Return true if the owner handled the key; false keeps the default behaviour.
    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool
    /// The user pasted or dropped a file. Return the Markdown that refers to it, for example
    /// `![name](att:HASH)`, or nil to refuse it (F032).
    func editor(_ editor: any NoteEditor, attach data: Data, name: String) -> String?
}

public extension NoteEditorDelegate {
    func editorTextDidChange(_ editor: any NoteEditor) {}
    func editor(_ editor: any NoteEditor, leaveAt edge: EditorEdge, x: Double) -> Bool { false }
    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool { false }
    func editor(_ editor: any NoteEditor, attach data: Data, name: String) -> String? { nil }
}

/// A Markdown editor for one text.
@MainActor
public protocol NoteEditor: AnyObject {
    /// The view to put in a window.
    var view: PlatformView { get }
    var delegate: (any NoteEditorDelegate)? { get set }
    /// Shows the text with the cursor at `location`, which is on the screen. Clears the undo
    /// history and the changes.
    func open(_ text: String, at location: Int)
    /// The full text now.
    var text: String { get }
    /// False for a read-only note: the user can select and copy, not change the text.
    var isEditable: Bool { get set }
    /// The changes since the last call or since `open`, in order.
    func takeChanges() -> [TextSplice]
    var selection: EditorSelection { get set }
    func perform(_ command: EditorCommand)
    var theme: EditorTheme { get set }
    var reading: ReadingSettings { get set }
    /// Makes the editor the target of the keyboard.
    func focus()
    /// Puts the cursor on the first or the last line, at the horizontal position `x`.
    func placeCaret(at edge: EditorEdge, x: Double)

    // For the tests and the benchmarks of the protocol.

    /// Gives the input as if the user typed it.
    func simulate(_ input: EditorInput)
    /// Does the layout and the display now.
    func flush()
    /// True if the location is in the visible part of the editor.
    func isVisible(_ location: Int) -> Bool
    /// The style names of the styler at the location.
    func styles(at location: Int) -> Set<StyleName>
}

/// The name of a style of web/app/src/lib/styler.js, for the tests of the editor (`styles(at:)`).
public enum StyleName: Hashable, Sendable {
    case heading(Int)
    case strong, emphasis, strikethrough
    /// Inline code, with its backticks.
    case code
    /// A line in a fenced code block.
    case codeBlock
    /// A line that opens or closes a code block.
    case fence
    /// Each line of a block quote.
    case quote
    /// The mark of a list item, such as "- " or "1. ".
    case listMark
    /// The mark "[ ]" or "[x]" of a task.
    case task(done: Bool)
    /// The text of a done task.
    case doneText
    /// A link, "[text](url)" or "[[name]]".
    case link
    /// A tag, such as #idea or #area/project.
    case tag
    /// A line of a table: it starts with "|". The pipes are `.syntax`; the cells get inline styles.
    /// The editor decides from the lines around it whether the line is in a table.
    case tableRow
    /// The delimiter line of a table, such as "|---|:--:|".
    case tableRule
    /// A horizontal rule, such as "---" or "* * *".
    case rule
    /// A Markdown character, such as * or #. The editor shows it quieter.
    case syntax
}
