import AppKit
import ChaozCore

/// The texts and the checks of Settings › AI Endpoints, apart from the views for the tests (F035).
enum EndpointText {
    static let scopes = ["All Notes", "Notes with a Tag", "The Open Note"]

    /// The items of the scope menu. An endpoint with selected notes gets a fourth item that keeps them.
    static func scopeItems(keeping notes: [String]) -> [String] {
        notes.isEmpty ? scopes : scopes + [notes.count == 1 ? "Its 1 note" : "Its \(notes.count) notes"]
    }

    /// The item of the scope menu for an endpoint: All Notes, Notes with a Tag, or Its Notes.
    static func scopeIndex(_ s: EndpointSpec) -> Int {
        switch s.scope {
        case "tag": 1
        case "notes": 3
        default: 0
        }
    }

    static func scope(_ s: EndpointSpec) -> String {
        let base: String
        switch s.scope {
        case "tag": base = "#\(s.tag)"
        case "notes": base = s.notes.count == 1 ? "1 note" : "\(s.notes.count) notes"
        default: base = "All notes"
        }
        return s.shared ? base + " + shared" : base
    }

    static func rights(_ s: EndpointSpec) -> String {
        (["read"] + (s.write ? ["write"] : []) + (s.create ? ["create"] : [])).joined(separator: ", ")
            + (s.mark.isEmpty ? "" : ", marks #\(s.mark)")
    }

    /// The endpoint of the form, or the reason why the form is not complete. `keptNotes` are the
    /// notes of the endpoint that the form changes, for the scope item Its Notes.
    static func spec(name: String, scopeIndex: Int, tag: String, openNote: String?, keptNotes: [String] = [], shared: Bool, write: Bool, create: Bool,
                     ends: Date?, mark: String = "") -> Result<EndpointSpec, EndpointFormError> {
        let n = name.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { return .failure(.init(text: "Type a name for the endpoint.")) }
        let m = mark.trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: "#"))
        if m.contains(where: { $0.isWhitespace || $0 == "#" }) { return .failure(.init(text: "The mark tag is one word with no space.")) }
        var scope = "all", t = "", notes: [String] = []
        switch scopeIndex {
        case 1:
            t = tag.trimmingCharacters(in: .whitespaces).trimmingCharacters(in: CharacterSet(charactersIn: "#"))
            if t.isEmpty { return .failure(.init(text: "Type the tag of the notes.")) }
            scope = "tag"
        case 2:
            guard let openNote else { return .failure(.init(text: "Open a note first.")) }
            scope = "notes"
            notes = [openNote]
        case 3:
            if keptNotes.isEmpty { return .failure(.init(text: "Open a note first.")) }
            scope = "notes"
            notes = keptNotes
        default: break
        }
        let endsMs = ends.map { UInt64(max(0, $0.timeIntervalSince1970) * 1000) } ?? 0
        return .success(EndpointSpec(name: n, scope: scope, tag: t, notes: notes, shared: shared, write: write, create: create, endsMs: endsMs, mark: m))
    }

    static func call(_ c: EndpointCall, title: (String) -> String?) -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd HH:mm:ss"
        let at = f.string(from: Date(timeIntervalSince1970: Double(c.atMs) / 1000))
        let note = c.note.isEmpty ? "" : "  " + (title(c.note) ?? c.note)
        return "\(at)  \(c.tool)\(note)"
    }
}

struct EndpointFormError: Error, Equatable { let text: String }

/// Settings › AI Endpoints: the MCP endpoints of the user on the server (ADR-030). A new endpoint
/// reads only, until the user gives it more rights. The form shows the selected endpoint and
/// changes it, or makes a new one when no endpoint is selected (F083).
@MainActor
final class EndpointsWindow: NSWindowController, NSTableViewDelegate, NSTableViewDataSource {
    /// Runs a call of the sync client off the main thread.
    var run: ((@escaping (SyncClient) throws -> Any, @escaping (Result<Any, Error>) -> Void) -> Void)?
    /// The open note, for the scope The Open Note.
    var openNote: (() -> String?)?
    /// The title of a note, for the log.
    var title: ((String) -> String?)?

    private(set) var endpoints: [EndpointInfo] = []
    private let table = NSTableView()
    private let info = NSTextField(wrappingLabelWithString: "")
    private let name = NSTextField(string: "")
    private let scope = NSPopUpButton()
    private let tag = NSTextField(string: "")
    private let shared = NSButton(checkboxWithTitle: "Include the notes that other users share", target: nil, action: nil)
    private let write = NSButton(checkboxWithTitle: "Can change notes", target: nil, action: nil)
    private let create = NSButton(checkboxWithTitle: "Can create notes", target: nil, action: nil)
    private let endsOn = NSButton(checkboxWithTitle: "Ends on", target: nil, action: nil)
    private let ends = NSDatePicker()
    private let mark = NSTextField(string: "")
    private let formTitle = NSTextField(labelWithString: "New endpoint")
    private var submit = NSButton()
    /// The endpoint that the form changes, or nil for a new endpoint.
    private(set) var editing: EndpointInfo?

    init() {
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 640, height: 620), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        w.title = "AI Endpoints"
        w.isReleasedWhenClosed = false
        super.init(window: w)
        build(in: w)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    private func build(in w: NSWindow) {
        for (id, title, width) in [("on", "On", 34.0), ("name", "Name", 150), ("scope", "Scope", 170), ("rights", "Rights", 150)] {
            let c = NSTableColumn(identifier: .init(id))
            c.title = title
            c.width = width
            table.addTableColumn(c)
        }
        table.delegate = self
        table.dataSource = self
        let list = NSScrollView()
        list.documentView = table
        list.hasVerticalScroller = true
        list.heightAnchor.constraint(equalToConstant: 180).isActive = true
        let actions = NSStackView(views: [
            button("Copy Address") { [weak self] in self?.copyAddress() },
            button("New Token…") { [weak self] in self?.newToken() },
            button("Show Log") { [weak self] in self?.showLog() },
            button("Delete") { [weak self] in self?.deleteSelected() },
        ])
        scope.addItems(withTitles: EndpointText.scopes)
        tag.placeholderString = "tag"
        name.placeholderString = "Claude"
        ends.datePickerElements = .yearMonthDay
        ends.dateValue = Date().addingTimeInterval(30 * 86400)
        mark.placeholderString = "ai-assisted"
        let markHint = NSTextField(wrappingLabelWithString: "The server adds this tag to each note that the agent creates or changes. Empty: no tag.")
        markHint.textColor = Noir.secondaryText
        markHint.font = .systemFont(ofSize: NSFont.smallSystemFontSize)
        markHint.preferredMaxLayoutWidth = 380
        submit = button("Make Endpoint") { [weak self] in self?.save() }
        submit.keyEquivalent = "\r"
        let form = NSGridView(views: [
            [NSTextField(labelWithString: "Name"), name],
            [NSTextField(labelWithString: "Scope"), NSStackView(views: [scope, tag])],
            [NSGridCell.emptyContentView, shared],
            [NSTextField(labelWithString: "Rights"), write],
            [NSGridCell.emptyContentView, create],
            [NSGridCell.emptyContentView, NSStackView(views: [endsOn, ends])],
            [NSTextField(labelWithString: "Mark tag"), mark],
            [NSGridCell.emptyContentView, markHint],
            [NSGridCell.emptyContentView, NSStackView(views: [submit, button("New") { [weak self] in self?.startNew() }])],
        ])
        form.column(at: 0).xPlacement = .trailing
        info.textColor = Noir.secondaryText
        info.stringValue = "An agent of Claude or ChatGPT connects to the address of an endpoint. A new endpoint can only read."
        mark.widthAnchor.constraint(greaterThanOrEqualToConstant: 200).isActive = true
        let stack = NSStackView(views: [list, actions, NSBox.separator(), formTitle, form, info])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        stack.edgeInsets = NSEdgeInsets(top: 14, left: 14, bottom: 14, right: 14)
        stack.translatesAutoresizingMaskIntoConstraints = false
        guard let c = w.contentView else { return }
        c.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: c.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: c.trailingAnchor),
            stack.topAnchor.constraint(equalTo: c.topAnchor),
            list.widthAnchor.constraint(equalTo: stack.widthAnchor, constant: -28),
        ])
    }

    func refresh() {
        run?({ try $0.endpoints() }) { [weak self] r in
            switch r {
            case .success(let v): self?.show(v as? [EndpointInfo] ?? [])
            case .failure(let e): self?.info.stringValue = "The server did not answer: \(e.localizedDescription)"
            }
        }
    }

    func show(_ list: [EndpointInfo]) {
        endpoints = list
        table.reloadData()
        // The endpoint of the form stays selected after the list comes again.
        if let id = editing?.id, let row = list.firstIndex(where: { $0.id == id }) {
            table.selectRowIndexes([row], byExtendingSelection: false)
        } else if editing != nil {
            startNew()
        }
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard let e = selected else { return }
        if e.id != editing?.id { fill(e) }
    }

    /// The form shows the endpoint, to change it.
    func fill(_ e: EndpointInfo) {
        editing = e
        let s = e.spec
        formTitle.stringValue = "Endpoint \(s.name)"
        submit.title = "Save Changes"
        name.stringValue = s.name
        scope.removeAllItems()
        scope.addItems(withTitles: EndpointText.scopeItems(keeping: s.scope == "notes" ? s.notes : []))
        scope.selectItem(at: EndpointText.scopeIndex(s))
        tag.stringValue = s.tag
        shared.state = s.shared ? .on : .off
        write.state = s.write ? .on : .off
        create.state = s.create ? .on : .off
        endsOn.state = s.endsMs > 0 ? .on : .off
        if s.endsMs > 0 { ends.dateValue = Date(timeIntervalSince1970: Double(s.endsMs) / 1000) }
        mark.stringValue = s.mark
    }

    /// An empty form for a new endpoint, and no selection.
    func startNew() {
        editing = nil
        table.deselectAll(nil)
        formTitle.stringValue = "New endpoint"
        submit.title = "Make Endpoint"
        name.stringValue = ""
        scope.removeAllItems()
        scope.addItems(withTitles: EndpointText.scopes)
        tag.stringValue = ""
        for b in [shared, write, create, endsOn] { b.state = .off }
        ends.dateValue = Date().addingTimeInterval(30 * 86400)
        mark.stringValue = ""
    }

    func numberOfRows(in tableView: NSTableView) -> Int { endpoints.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let e = endpoints[row]
        switch tableColumn?.identifier.rawValue {
        case "on":
            let id = e.id
            let b = button("") { [weak self] in self?.toggle(id) }
            b.setButtonType(.switch)
            b.state = e.enabled ? .on : .off
            return b
        case "name": return NSTextField(labelWithString: e.spec.name)
        case "scope": return NSTextField(labelWithString: EndpointText.scope(e.spec))
        default: return NSTextField(labelWithString: EndpointText.rights(e.spec) + (e.spec.endsMs > 0 ? ", ends" : ""))
        }
    }

    private var selected: EndpointInfo? {
        let r = table.selectedRow
        return r >= 0 && r < endpoints.count ? endpoints[r] : nil
    }

    private func toggle(_ id: String) {
        guard let e = endpoints.first(where: { $0.id == id }) else { return }
        run?({ try $0.setEndpointEnabled(id: id, enabled: !e.enabled) }) { [weak self] r in
            if case .failure(let err) = r { self?.info.stringValue = "The server refused: \(err.localizedDescription)" }
            self?.refresh()
        }
    }

    /// Makes the endpoint of the form, or saves the changes of the selected endpoint.
    private func save() {
        let kept = editing.map { $0.spec.scope == "notes" ? $0.spec.notes : [] } ?? []
        let r = EndpointText.spec(name: name.stringValue, scopeIndex: scope.indexOfSelectedItem, tag: tag.stringValue, openNote: openNote?(),
                                  keptNotes: kept, shared: shared.state == .on, write: write.state == .on, create: create.state == .on,
                                  ends: endsOn.state == .on ? ends.dateValue : nil, mark: mark.stringValue)
        switch r {
        case .failure(let e): info.stringValue = e.text
        case .success(let spec) where editing != nil:
            let id = editing!.id
            run?({ try $0.changeEndpoint(id: id, spec: spec) }) { [weak self] r in
                switch r {
                case .success(let v):
                    if let e = v as? EndpointInfo {
                        self?.info.stringValue = "Saved \(e.spec.name). Its address stays: \(e.url)"
                        self?.editing = e
                        self?.fill(e)
                    }
                    self?.refresh()
                case .failure(let e): self?.info.stringValue = "The server refused: \(e.localizedDescription)"
                }
            }
        case .success(let spec):
            run?({ try $0.createEndpoint(spec: spec) }) { [weak self] r in
                switch r {
                case .success(let v):
                    if let e = v as? EndpointInfo { self?.info.stringValue = "Made \(e.spec.name). Its address: \(e.url)" }
                    self?.startNew()
                    self?.refresh()
                case .failure(let e): self?.info.stringValue = "The server refused: \(e.localizedDescription)"
                }
            }
        }
    }

    private func copyAddress() {
        guard let e = selected else { info.stringValue = "Select an endpoint."; return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(e.url, forType: .string)
        info.stringValue = "Copied \(e.url)"
    }

    /// A long token, for an agent that cannot sign in with OAuth. It shows once.
    private func newToken() {
        guard let e = selected else { info.stringValue = "Select an endpoint."; return }
        run?({ try $0.endpointToken(id: e.id) }) { [weak self] r in
            guard case .success(let v) = r, let t = v as? String else { self?.info.stringValue = "The server did not give a token."; return }
            let a = NSAlert()
            a.messageText = "The token of \(e.spec.name)"
            a.informativeText = "Give it to the agent as a bearer token. It shows only now. A new token stops the old one."
            let field = NSTextField(string: t)
            field.isEditable = false
            field.isSelectable = true
            field.frame = NSRect(x: 0, y: 0, width: 360, height: 22)
            a.accessoryView = field
            a.addButton(withTitle: "Copy and Close")
            a.addButton(withTitle: "Close")
            if a.runModal() == .alertFirstButtonReturn {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(t, forType: .string)
            }
            self?.refresh()
        }
    }

    private func showLog() {
        guard let e = selected else { info.stringValue = "Select an endpoint."; return }
        run?({ try $0.endpointLog(id: e.id) }) { [weak self] r in
            guard let self, case .success(let v) = r, let calls = v as? [EndpointCall] else { return }
            let text = calls.isEmpty ? "No call yet." : calls.map { EndpointText.call($0, title: { self.title?($0) }) }.joined(separator: "\n")
            let a = NSAlert()
            a.messageText = "The calls of \(e.spec.name)"
            let scroll = NSTextView.scrollableTextView()
            scroll.frame = NSRect(x: 0, y: 0, width: 520, height: 260)
            (scroll.documentView as? NSTextView)?.string = text
            (scroll.documentView as? NSTextView)?.isEditable = false
            (scroll.documentView as? NSTextView)?.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
            a.accessoryView = scroll
            a.runModal()
        }
    }

    private func deleteSelected() {
        guard let e = selected else { info.stringValue = "Select an endpoint."; return }
        let a = NSAlert()
        a.messageText = "Delete the endpoint \(e.spec.name)?"
        a.informativeText = "Each agent of this endpoint loses its access at once."
        a.addButton(withTitle: "Delete")
        a.addButton(withTitle: "Cancel")
        guard a.runModal() == .alertFirstButtonReturn else { return }
        run?({ try $0.deleteEndpoint(id: e.id) }) { [weak self] _ in self?.refresh() }
    }

    private func button(_ title: String, _ f: @escaping () -> Void) -> NSButton {
        let a = Action(f)
        let b = NSButton(title: title, target: a, action: #selector(Action.fire))
        objc_setAssociatedObject(b, &Action.key, a, .OBJC_ASSOCIATION_RETAIN)
        return b
    }
}

extension NSBox {
    static func separator() -> NSBox {
        let b = NSBox()
        b.boxType = .separator
        return b
    }
}
