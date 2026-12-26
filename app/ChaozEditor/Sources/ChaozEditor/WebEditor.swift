#if os(macOS)
import AppKit
#else
import UIKit
#endif
import WebKit

// The engine of text notes (ADR-041, F065, F066): the editor of the web client (CodeMirror 6,
// web/app/src/lib/editor.js) in a WKWebView, behind `NoteEditor`. The page is
// web/app/src/host/mac.js; `node web/app/scripts/build-mac-editor.mjs` builds it into WebEditor/
// of this package.
//
// - The page owns the text. This class keeps a copy: the page sends each change as splices in
//   UTF-16 units, the same as `TextSplice`, and the copy applies them. So `text`, `selection`,
//   and `takeChanges()` answer at once.
// - With `waits` (the default, for the tests), a call waits for the page: it runs the main run
//   loop until the page answers, so that the protocol stays synchronous. WKWebView answers on the
//   main queue, so a call from a block of the main queue (a Task on the main actor,
//   DispatchQueue.main.async) cannot wait. The app sets `waits` to false: a call goes to the page,
//   and the answer comes later. The copy of the text and the selection is right at once.
// - The keys of `EditorKey` and the cursor at an edge ask the owner over a message with a reply.
//   If the owner does not take them, the page does the normal thing.
//
// - An image of an attachment loads over the scheme chaoz-att from the file that
//   `attachmentFile` gives. A pasted or dropped file goes to the delegate (`attach`).
// - Find in Note (performFindPanelAction:) opens the find panel of the editor.
// - The page cannot go to a different address: a dropped link or file does not replace it.
// - If the web content process ends (iOS ends it under memory pressure), the page loads again
//   and gets the text, the selection, and the outline back from the copy (F110).
// - On iOS (ADR-048), `view` is a container with the web view and the outline bar: the commands
//   of the outline that a touch keyboard has no keys for, above the keyboard (OutlineBar.swift).
// - The page also shows the outline of a note (OutlineView.svelte of the web client, ADR-042) in
//   place of the editor. The rows come from the store, and each command goes back to the store as
//   the steps of outline_edit, through `outlineDelegate`.

/// The owner of the outline in the page (F068): the store of the app.
@MainActor
public protocol WebOutlineDelegate: AnyObject {
    /// Runs the steps (JSON, as outline_edit of the core) in one batch; gives the ids of the new
    /// items, or throws, and then no step stays.
    func outlineEdit(_ steps: String) throws -> [String]
    /// The outline of the open note again, as JSON of outline_json.
    func outlineRows() -> String?
    /// The outline changed: the list of notes and the status line can show it.
    func outlineChanged()
    /// The store refused a command; the page reads the outline again.
    func outlineFailed(_ message: String)
    /// Opens an item as a note (g o).
    func outlineOpen(_ id: String)
    /// The mode of the outline changed: the command mode or the edit of a row, the letters of a
    /// command typed so far, and Hide Done. The values are also in `WebEditor.outlineMode`.
    func outlineModeChanged()
}

public extension WebOutlineDelegate {
    func outlineModeChanged() {}
}

/// The state of the outline in the page, for the status line of the app.
public struct OutlineMode: Equatable, Sendable {
    /// True while a row is in the edit, false in the command mode.
    public var editing = false
    /// The letters of a command typed so far, such as "d" of "dd".
    public var pending = ""
    public var hidesDone = false
    public init() {}
}

@MainActor
public final class WebEditor: NSObject, NoteEditor {
    public let webView: WKWebView
    #if os(macOS)
    public var view: NSView { webView }
    #else
    public var view: UIView { container }
    private lazy var container = EditorContainer(editor: self)
    /// The bar of outline commands above the keyboard.
    var outlineBar: OutlineBar { container.bar }
    #endif
    public weak var delegate: (any NoteEditorDelegate)?

    /// False: calls do not wait for the page. See the header.
    public var waits = true
    /// The calls before the page is ready, without `waits`.
    private var early: [(String, [String: Any], ((Any?) -> Void)?)] = []

    /// The time from `init` until the page is ready, in ms: the cost of a cold editor.
    public private(set) var loadTime: Double?
    /// How often the page loaded again after its process ended.
    public private(set) var restarts = 0
    /// True from the end of the process until the page has the text again.
    private var restoring = false
    /// The last mode of `setEditing`, for a page that loads again.
    private var editingMode: Bool?

    private let mirror = NSMutableString()
    private var changes: [TextSplice] = []
    private var sel = EditorSelection(location: 0)
    private var gen = 0
    private var ready = false
    /// The page could not load or start: calls return at once.
    private var broken = false
    private let started = CACurrentMediaTime()

    public var theme: EditorTheme { didSet { if theme != oldValue { applyLook() } } }
    public var reading: ReadingSettings { didSet { if reading != oldValue { applyLook() } } }
    public var isEditable = true {
        didSet { if isEditable != oldValue { call("return await chaoz.setEditable(on)", ["on": isEditable]) } }
    }

    /// The edit mode (true) or the read mode (false) of the texts and outlines that open from now
    /// on. In the read mode the page shows the button Edit at the top right; only a tick of a
    /// task changes the note. The page starts in the edit mode.
    public func setEditing(_ on: Bool) {
        editingMode = on
        call("return await chaoz.setEditing(on)", ["on": on])
    }

    /// The file of an attachment by its hash, for its image.
    public var attachmentFile: ((String) -> URL?)?

    /// The owner of the outline (F068).
    public weak var outlineDelegate: (any WebOutlineDelegate)?
    /// True while the page shows an outline in place of the editor.
    public private(set) var showsOutline = false
    /// The mode of the outline in the page.
    public private(set) var outlineMode = OutlineMode()

    /// The page of the editor in the resources of this package.
    public static var pageURL: URL? {
        // In the app, the resource bundle is in Contents/Resources: flat from the build system of
        // SwiftPM, with Contents/Resources from the build system of Xcode. Bundle.module of the
        // SwiftPM build system does not look there and stops the app, so the app looks first.
        if let resources = Bundle.main.resourceURL?.appendingPathComponent("ChaozEditor_ChaozEditor.bundle") {
            for dir in ["WebEditor", "Contents/Resources/WebEditor"] {
                let url = resources.appendingPathComponent(dir).appendingPathComponent("index.html")
                if FileManager.default.fileExists(atPath: url.path) { return url }
            }
        }
        // The tests of the package: the bundle is in the build folder.
        return Bundle.module.url(forResource: "index", withExtension: "html", subdirectory: "WebEditor")
    }

    /// True if the page is built: its script is next to it.
    public static var isAvailable: Bool {
        guard let url = pageURL else { return false }
        return FileManager.default.fileExists(atPath: url.deletingLastPathComponent().appendingPathComponent("editor.js").path)
    }

    public init(theme: EditorTheme = .light, reading: ReadingSettings = ReadingSettings()) {
        self.theme = theme
        self.reading = reading
        let config = WKWebViewConfiguration()
        // The editor draws each frame also when the app is not active.
        config.preferences.inactiveSchedulingPolicy = .none
        let images = AttachmentScheme()
        config.setURLSchemeHandler(images, forURLScheme: "chaoz-att")
        config.userContentController = WKUserContentController()
        let web = EditorWebView(frame: CGRect(x: 0, y: 0, width: 600, height: 400), configuration: config)
        webView = web
        super.init()
        web.editor = self
        images.editor = self
        config.userContentController.addScriptMessageHandler(Relay(self), contentWorld: .page, name: "chaoz")
        // The errors of the page go to the log of the app.
        config.userContentController.addUserScript(WKUserScript(source: """
            const report = (text) => webkit.messageHandlers.chaoz.postMessage({ type: "error", text });
            addEventListener("error", (e) => report(`${e.message} ${e.filename}:${e.lineno}`));
            addEventListener("unhandledrejection", (e) => report(`${e.reason}`));
            """, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        webView.navigationDelegate = Relay.navigation
        // The page draws its own background, with the color of the theme.
        #if os(macOS)
        webView.setValue(false, forKey: "drawsBackground")
        #else
        webView.isOpaque = false
        webView.backgroundColor = .clear
        webView.scrollView.backgroundColor = .clear
        // The page scrolls the editor itself: the web view does not scroll, bounce, or zoom.
        webView.scrollView.isScrollEnabled = false
        webView.scrollView.bounces = false
        webView.scrollView.contentInsetAdjustmentBehavior = .never
        #endif
        if let url = Self.pageURL {
            webView.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
        } else {
            broken = true
            NSLog("WebEditor: no page; run node web/app/scripts/build-mac-editor.mjs")
        }
    }

    // MARK: NoteEditor

    public func open(_ text: String, at location: Int) {
        gen += 1
        mirror.setString(text)
        changes = []
        sel = EditorSelection(location: min(location, mirror.length))
        call("return await chaoz.open(text, at, gen)", ["text": text, "at": location, "gen": gen])
    }

    public var text: String { mirror as String }

    public func takeChanges() -> [TextSplice] {
        defer { changes = [] }
        return changes
    }

    public var selection: EditorSelection {
        get { sel }
        set {
            sel = newValue
            call("return await chaoz.select(location, length)", ["location": newValue.location, "length": newValue.length])
        }
    }

    public func perform(_ command: EditorCommand) {
        // In the outline, the commands go to the outline: task and done are states of items,
        // undo is the undo of the outline.
        if showsOutline {
            switch command {
            case .task: return outlineCommand("task")
            case .toggleDone: return outlineCommand("toggleDone")
            case .doneNote: return outlineCommand("doneNote")
            case .undo: return outlineCommand("undo")
            case .bold: return outlineCommand("bold")
            case .italic: return outlineCommand("italic")
            case .code: return outlineCommand("code")
            case .link: return outlineCommand("link")
            case .strikethrough: return outlineCommand("strikethrough")
            default: return
            }
        }
        let name: String
        switch command {
        case .bold: name = "bold"
        case .italic: name = "italic"
        case .code: name = "code"
        case .strikethrough: name = "strikethrough"
        case .link: name = "link"
        case .heading(let n): name = "heading\(n)"
        case .task: name = "task"
        case .toggleDone: name = "toggleDone"
        case .doneNote: name = "doneNote"
        case .quote: name = "quote"
        case .bulletList: name = "bulletList"
        case .table: name = "table"
        case .undo: name = "undo"
        case .redo: name = "redo"
        }
        call("return await chaoz.perform(name)", ["name": name])
    }

    public func focus() {
        #if os(macOS)
        webView.window?.makeFirstResponder(webView)
        #else
        _ = webView.becomeFirstResponder()
        #endif
        call("return await chaoz.focus()")
    }

    public func placeCaret(at edge: EditorEdge, x: Double) {
        call("return await chaoz.placeCaret(edge, x)", ["edge": edge == .top ? "top" : "bottom", "x": x])
    }

    public func simulate(_ input: EditorInput) {
        let arg: [String: Any]
        switch input {
        case .type(let s): arg = ["type": s]
        case .returnKey: arg = ["key": "returnKey"]
        case .backspace: arg = ["key": "backspace"]
        case .tab: arg = ["key": "tab"]
        case .shiftTab: arg = ["key": "shiftTab"]
        case .escape: arg = ["key": "escape"]
        case .up: arg = ["key": "up"]
        case .down: arg = ["key": "down"]
        }
        call("return await chaoz.simulate(input)", ["input": arg])
    }

    // MARK: The outline (F068)

    /// Shows the outline of the rows (JSON of outline_json of the core) in place of the text.
    /// With `item`, that item shows, with the text from `at` to `at + length` selected (a match).
    public func openOutline(_ json: String, item: String? = nil, at: Int = 0, length: Int = 0) {
        showsOutline = true
        outlineShown()
        let shows: Any = item.map { ["id": $0, "at": at, "length": length] as [String: Any] } ?? NSNull()
        call("return await chaoz.openOutline(json, item)", ["json": json, "item": shows])
    }

    /// Shows the text editor again.
    public func closeOutline() {
        guard showsOutline else { return }
        showsOutline = false
        outlineMode = OutlineMode()
        outlineShown()
        call("return await chaoz.closeOutline()")
    }

    /// Convert to Outline (ADR-023) of the note of the rows: the lines after the first line of its
    /// text become items, or an empty first item comes. The outline shows. `done` gets the number
    /// of new items.
    public func convertToOutline(_ json: String, done: @escaping (Int) -> Void = { _ in }) {
        showsOutline = true
        outlineShown()
        call("return await chaoz.textToOutline(json)", ["json": json]) { done(($0 as? NSNumber)?.intValue ?? 0) }
    }

    /// Convert to Text (ADR-023) of the outline that shows: the items become list lines after the
    /// note text and go to the trash. The editor shows the new text; `done` gets it.
    public func convertToText(done: @escaping (String?) -> Void = { _ in }) {
        guard showsOutline else { return done(nil) }
        call("return await chaoz.outlineToText()") { [weak self] value in
            guard let self, let text = value as? String else { return done(nil) }
            self.showsOutline = false
            self.outlineMode = OutlineMode()
            self.outlineShown()
            self.open(text, at: (text as NSString).length)
            done(text)
        }
    }

    /// Export (F017): the note of the rows with its outline as Markdown ("md") or OPML ("opml").
    public func export(_ json: String, as kind: String, done: @escaping (String?) -> Void) {
        call("return await chaoz.exportNote(json, kind)", ["json": json, "kind": kind]) { done($0 as? String) }
    }

    /// A new copy of the outline from the store; the outline keeps its state.
    public func reloadOutline(_ json: String) {
        call("return await chaoz.reloadOutline(json)", ["json": json])
    }

    /// A command of a menu in the outline: task, toggleDone, bold, or a command of
    /// web/app/src/lib/outlinekeys.js such as indent, moveUp, collapseAll, undo.
    public func outlineCommand(_ name: String) {
        call("return await chaoz.outlineCommand(name)", ["name": name])
    }

    /// The outline as the page shows it, for the tests: { lines, mode, selected, ... }.
    public func outlineSnapshot() -> [String: Any]? {
        call("return await chaoz.outlineSnapshot()") as? [String: Any]
    }

    /// Attachments arrived: each image loads again.
    public func refreshImages() {
        call("return await chaoz.refreshImages()")
    }

    /// Find in Note: "show", "next", "previous", or "close". On iOS, the app calls it from its
    /// own button or key, because iOS has no find panel action for the web view.
    public func find(_ action: String) {
        call("return await chaoz.find(action)", ["action": action])
    }

    public func flush() {
        call("return await chaoz.flush()")
    }

    public func isVisible(_ location: Int) -> Bool {
        call("return await chaoz.isVisible(at)", ["at": location]) as? Bool ?? false
    }

    public func styles(at location: Int) -> Set<StyleName> {
        let names = call("return await chaoz.styles(at)", ["at": location]) as? [String] ?? []
        return Set(names.compactMap(Self.style))
    }

    /// The StyleName of a style name of web/app/src/lib/styler.js.
    static func style(_ name: String) -> StyleName? {
        switch name {
        case "strong": return .strong
        case "emphasis": return .emphasis
        case "strikethrough": return .strikethrough
        case "code": return .code
        case "codeBlock": return .codeBlock
        case "fence": return .fence
        case "quote": return .quote
        case "listMark": return .listMark
        case "task": return .task(done: false)
        case "taskDone": return .task(done: true)
        case "doneText": return .doneText
        case "link": return .link
        case "tag": return .tag
        case "tableRow": return .tableRow
        case "tableRule": return .tableRule
        case "rule": return .rule
        case "syntax": return .syntax
        default:
            if name.hasPrefix("heading"), let n = Int(name.dropFirst(7)) { return .heading(n) }
            return nil
        }
    }

    // MARK: The page

    /// Runs `body` as an async function of the page and waits for its result. A state in the
    /// result (changes and selection) goes into the copy.
    /// `completion` gets the result also without `waits`, when the page answers.
    @discardableResult
    private func call(_ body: String, _ arguments: [String: Any] = [:], completion: ((Any?) -> Void)? = nil) -> Any? {
        if !waits {
            if broken { completion?(nil); return nil }
            guard ready else {
                early.append((body, arguments, completion))
                return nil
            }
            webView.callAsyncJavaScript(body, arguments: arguments, in: nil, in: .page) { [weak self] result in
                switch result {
                case .success(let v):
                    if let state = v as? [String: Any] { self?.take(state) }
                    completion?(v)
                case .failure(let e):
                    NSLog("WebEditor: \(e)")
                    completion?(nil)
                }
            }
            return nil
        }
        wait { self.ready || self.broken }
        guard ready else { completion?(nil); return nil }
        var done = false
        var value: Any?
        webView.callAsyncJavaScript(body, arguments: arguments, in: nil, in: .page) { result in
            switch result {
            case .success(let v): value = v
            case .failure(let e): NSLog("WebEditor: \(e)")
            }
            done = true
        }
        wait { done }
        if let state = value as? [String: Any] { take(state) }
        completion?(value)
        return value
    }

    private func wait(_ condition: () -> Bool, timeout: TimeInterval = 10) {
        let end = Date().addingTimeInterval(timeout)
        while !condition() && Date() < end {
            RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.001))
        }
    }

    /// The changes and the selection of the page, if they are of the text that shows now.
    private func take(_ state: [String: Any]) {
        guard (state["gen"] as? NSNumber)?.intValue == gen else { return }
        if let list = state["changes"] as? [[String: Any]], !list.isEmpty {
            for c in list {
                let s = TextSplice(at: (c["at"] as? NSNumber)?.intValue ?? 0,
                                   delete: (c["delete"] as? NSNumber)?.intValue ?? 0,
                                   insert: c["insert"] as? String ?? "")
                mirror.replaceCharacters(in: NSRange(location: s.at, length: s.delete), with: s.insert)
                changes.append(s)
            }
            delegate?.editorTextDidChange(self)
        }
        if let s = state["sel"] as? [String: Any] {
            sel = EditorSelection(location: (s["location"] as? NSNumber)?.intValue ?? 0,
                                  length: (s["length"] as? NSNumber)?.intValue ?? 0)
        }
    }

    fileprivate func receive(_ body: Any, reply: @escaping (Any?, String?) -> Void) {
        guard let m = body as? [String: Any], let type = m["type"] as? String else { return reply(nil, nil) }
        switch type {
        case "ready":
            ready = true
            if loadTime == nil { loadTime = (CACurrentMediaTime() - started) * 1000 }
            applyLook()
            if restoring { restore() }
            let calls = early
            early = []
            for (body, arguments, completion) in calls { call(body, arguments, completion: completion) }
            reply(nil, nil)
        case "state":
            take(m)
            reply(nil, nil)
        case "error":
            NSLog("WebEditor: the page: \(m["text"] ?? "")")
            if !ready { broken = true }
            reply(nil, nil)
        case "key":
            let key: EditorKey? = switch m["key"] as? String {
            case "returnKey": .returnKey
            case "backspaceAtStart": .backspaceAtStart
            case "tab": .tab
            case "shiftTab": .shiftTab
            case "escape": .escape
            default: nil
            }
            reply(key.map { delegate?.editor(self, didPress: $0) ?? false } ?? false, nil)
        case "open":
            // A click on a link (F096): a web address opens in the default browser. The page
            // itself cannot navigate.
            if let text = m["url"] as? String, let url = URL(string: text),
               let scheme = url.scheme?.lowercased(), ["http", "https", "mailto"].contains(scheme) {
                #if os(macOS)
                NSWorkspace.shared.open(url)
                #else
                UIApplication.shared.open(url)
                #endif
            }
            reply(nil, nil)
        case "attach":
            guard let data = (m["data"] as? String).flatMap({ Data(base64Encoded: $0) }) else { return reply(nil, nil) }
            reply(delegate?.editor(self, attach: data, name: m["name"] as? String ?? "file"), nil)
        case "outlineEdit":
            do {
                let ids = try outlineDelegate?.outlineEdit(m["steps"] as? String ?? "[]") ?? []
                reply(["ids": ids], nil)
            } catch {
                reply(["error": "\(error)"], nil)
            }
        case "outlineRows":
            reply(outlineDelegate?.outlineRows(), nil)
        case "outlineChanged":
            outlineDelegate?.outlineChanged()
            reply(nil, nil)
        case "outlineFailed":
            outlineDelegate?.outlineFailed(m["text"] as? String ?? "")
            reply(nil, nil)
        case "outlineMode":
            var mode = OutlineMode()
            mode.editing = m["editing"] as? Bool ?? false
            mode.pending = m["pending"] as? String ?? ""
            mode.hidesDone = m["hidesDone"] as? Bool ?? false
            if showsOutline, mode != outlineMode {
                outlineMode = mode
                outlineDelegate?.outlineModeChanged()
            }
            reply(nil, nil)
        case "openNote":
            if let id = m["id"] as? String { outlineDelegate?.outlineOpen(id) }
            reply(nil, nil)
        case "leave":
            let edge: EditorEdge = m["edge"] as? String == "top" ? .top : .bottom
            let x = (m["x"] as? NSNumber)?.doubleValue ?? 0
            reply(delegate?.editor(self, leaveAt: edge, x: x) ?? false, nil)
        default:
            reply(nil, nil)
        }
    }

    /// The web content process ended: the page loads again, and `restore` gives it the state.
    fileprivate func restart() {
        guard ready || restoring, let url = Self.pageURL else { return }
        NSLog("WebEditor: the web content process ended; the page loads again")
        ready = false
        restoring = true
        webView.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    }

    /// Gives a page that loaded again the text, the selection, the modes, and the outline of the
    /// copy. The text keeps its number, so that the changes that the app did not take yet stay.
    private func restore() {
        restoring = false
        // The answer of open sets the copy of the selection to the cursor: keep the selection first.
        let kept = sel
        call("return await chaoz.open(text, at, gen)", ["text": mirror as String, "at": kept.location, "gen": gen])
        if kept.length > 0 {
            call("return await chaoz.select(location, length)", ["location": kept.location, "length": kept.length])
        }
        if !isEditable { call("return await chaoz.setEditable(on)", ["on": false]) }
        if let on = editingMode { call("return await chaoz.setEditing(on)", ["on": on]) }
        if showsOutline, let json = outlineDelegate?.outlineRows() {
            call("return await chaoz.openOutline(json, item)", ["json": json, "item": NSNull()])
        }
        restarts += 1
    }

    /// The outline shows or hides: the bar of outline commands follows it on iOS.
    private func outlineShown() {
        #if os(iOS)
        container.showsBar = showsOutline
        #endif
    }

    /// The theme and the reading settings as the CSS values of web/app/src/editor.css.
    private func applyLook() {
        guard ready else { return }
        func css(_ c: EditorColor) -> String {
            String(format: "rgba(%d, %d, %d, %.3f)", Int(c.red * 255), Int(c.green * 255), Int(c.blue * 255), c.alpha)
        }
        var pill = theme.secondary
        pill.alpha = 0.22
        var code = theme.secondary
        code.alpha = 0.12
        let r = reading
        let values: [String: String] = [
            "--background": css(theme.background),
            "--text": css(theme.text),
            "--editor-secondary": css(theme.secondary),
            "--editor-syntax": css(theme.syntax),
            "--blood-red": css(theme.accent),
            "--editor-selection": css(theme.selection),
            "--editor-pill": css(pill),
            "--editor-code": css(code),
            "--sans": "\"\(theme.textFamily)\", -apple-system, sans-serif",
            "--mono": "\"\(theme.monoFamily)\", ui-monospace, monospace",
            "--note-font": r.font.css,
            "--reading-size": "\(r.fontSize)px",
            "--reading-height": "\(r.lineHeight)",
            "--reading-width": r.lineWidth.map { "\(Double($0) / 2)em" } ?? "none",
        ]
        #if os(iOS)
        container.bar.apply(theme)
        #endif
        let numbers: [String: Any] = ["fontSize": r.fontSize, "lineHeight": r.lineHeight, "lineWidth": r.lineWidth.map { $0 as Any } ?? NSNull(), "doneNotes": r.showsDoneNotes, "formatBar": r.showsFormatBar]
        call("return await chaoz.setLook(values, hide, reading)", ["values": values, "hide": r.hidesMarkdown, "reading": numbers])
    }
}

/// The web view of the editor: Find in Note goes to the find panel of the editor.
private final class EditorWebView: WKWebView {
    weak var editor: WebEditor?
    #if os(macOS)

    /// The menu of a right click starts with the commands of the done notes (F091). They go up
    /// the responder chain to the owner of the menus, which also sets the check mark.
    override func willOpenMenu(_ menu: NSMenu, with event: NSEvent) {
        super.willOpenMenu(menu, with: event)
        let done = NSMenuItem(title: "Done with Note", action: Selector(("doneNote:")), keyEquivalent: "")
        let show = NSMenuItem(title: "Show Done Notes", action: Selector(("toggleDoneNotes:")), keyEquivalent: "")
        menu.insertItem(.separator(), at: 0)
        menu.insertItem(show, at: 0)
        menu.insertItem(done, at: 0)
    }

    @objc func performFindPanelAction(_ sender: Any?) {
        let tag = (sender as? NSValidatedUserInterfaceItem)?.tag ?? Int(NSFindPanelAction.showFindPanel.rawValue)
        switch NSFindPanelAction(rawValue: UInt(tag)) {
        case .next: editor?.find("next")
        case .previous: editor?.find("previous")
        default: editor?.find("show")
        }
    }

    override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
        if item.action == #selector(performFindPanelAction(_:)) { return true }
        return super.validateUserInterfaceItem(item)
    }
    #endif
}

/// The bytes of an attachment for an image of the page: chaoz-att://file/HASH.
private final class AttachmentScheme: NSObject, WKURLSchemeHandler {
    weak var editor: WebEditor?

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        MainActor.assumeIsolated {
            let hash = task.request.url?.lastPathComponent ?? ""
            guard let url = task.request.url, let file = editor?.attachmentFile?(hash),
                  let data = try? Data(contentsOf: file) else {
                task.didFailWithError(URLError(.fileDoesNotExist))
                return
            }
            task.didReceive(URLResponse(url: url, mimeType: Self.mime(data), expectedContentLength: data.count, textEncodingName: nil))
            task.didReceive(data)
            task.didFinish()
        }
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}

    /// The type of an image by its first bytes. An attachment file has no extension.
    static func mime(_ d: Data) -> String {
        let b = [UInt8](d.prefix(12))
        func starts(_ p: [UInt8], at i: Int = 0) -> Bool { b.count >= i + p.count && Array(b[i..<(i + p.count)]) == p }
        if starts([0x89, 0x50, 0x4E, 0x47]) { return "image/png" }
        if starts([0xFF, 0xD8, 0xFF]) { return "image/jpeg" }
        if starts([0x47, 0x49, 0x46, 0x38]) { return "image/gif" }
        if starts([0x52, 0x49, 0x46, 0x46]) && starts([0x57, 0x45, 0x42, 0x50], at: 8) { return "image/webp" }
        if starts([0x66, 0x74, 0x79, 0x70], at: 4) { return "image/heic" }
        if starts([0x3C]) { return "image/svg+xml" }
        return "application/octet-stream"
    }
}

/// Logs a page that does not load, and keeps the page: a dropped link or file does not open.
private final class Navigation: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
        let page = WebEditor.pageURL?.standardizedFileURL.path
        let ok = action.request.url?.isFileURL == true && action.request.url?.standardizedFileURL.path == page
        decisionHandler(ok ? .allow : .cancel)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        NSLog("WebEditor: the page did not load: \(error)")
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        NSLog("WebEditor: the page did not load: \(error)")
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        MainActor.assumeIsolated { (webView as? EditorWebView)?.editor?.restart() }
    }
}

/// The handler of the messages of the page. It holds the editor weakly, because the content
/// controller holds the handler.
private final class Relay: NSObject, WKScriptMessageHandlerWithReply {
    weak var editor: WebEditor?
    static let navigation = Navigation()

    init(_ editor: WebEditor) { self.editor = editor }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage,
                               replyHandler: @escaping @MainActor @Sendable (Any?, String?) -> Void) {
        MainActor.assumeIsolated {
            guard let editor else { return replyHandler(nil, nil) }
            editor.receive(message.body, reply: replyHandler)
        }
    }
}
