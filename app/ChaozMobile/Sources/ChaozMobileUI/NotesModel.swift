import ChaozCore
import ChaozEditor
import ChaozShared
import Foundation
import Observation

/// The notes of the iOS app (F112): the sidebar filter, the search, the list, and the open note in
/// the one editor of the app. It follows the loop of the Mac app (AppDelegate of ChaozApp): the
/// editor sends its changes as splices, and a serial queue saves them in order.
@MainActor
@Observable
public final class NotesModel: NoteEditorDelegate, WebOutlineDelegate {
    /// A row of the note list.
    public struct Row: Identifiable, Equatable {
        public let id: String
        public let title: String
        public let detail: String
        public let changed: Date
    }

    /// A tag in the sidebar, with the tags below it.
    public struct TagRow: Identifiable, Hashable {
        public let id: String
        public let title: String
        public let children: [TagRow]?

        init(_ node: SidebarNode) {
            id = node.entry.map { if case .tag(let t) = $0 { t } else { node.title } } ?? node.title
            title = node.title
            children = node.children.isEmpty ? nil : node.children.map(TagRow.init)
        }
    }

    /// The fixed entries of the sidebar on iOS, in the order of the Mac app.
    public static let fixedEntries: [SidebarEntry] = [.all, .todo, .aiTodo, .today, .pinned, .shared, .untagged, .archive, .trash]

    @ObservationIgnored public let store: ChaozStore
    @ObservationIgnored public let editor: WebEditor
    @ObservationIgnored private let queue = DispatchQueue(label: "chaoz.save")
    @ObservationIgnored private var watcher: StoreWatcher?
    @ObservationIgnored private var seenVersion: UInt64 = 0
    @ObservationIgnored private var listRefresh: Timer?

    /// The sidebar entry that filters the list.
    public var filter: SidebarEntry = .all { didSet { if filter != oldValue { reload() } } }
    /// The search of the list; empty shows the notes of the filter.
    public var query = "" { didSet { if query != oldValue { reload() } } }
    public private(set) var tags: [TagRow] = []
    public private(set) var rows: [Row] = []
    /// The open note. Setting it opens the note in the editor.
    public var selection: String? { didSet { if selection != oldValue { open(selection) } } }
    /// True while the editor shows the outline of the open note.
    public private(set) var showsOutline = false
    /// True if the open note cannot change: shared to read, or refused by the server.
    public private(set) var readOnly = false

    /// - Parameter path: the store file, to see the writes of other processes; nil for none.
    public init(store: ChaozStore, path: String? = nil, editor: WebEditor? = nil) {
        let editor = editor ?? WebEditor()
        self.store = store
        self.editor = editor
        editor.waits = false
        editor.delegate = self
        editor.outlineDelegate = self
        seenVersion = (try? store.dataVersion()) ?? 0
        if let path {
            watcher = StoreWatcher(store: path) { [weak self] in self?.externalChange() }
        }
        reload()
    }

    /// The model on the store of the app, in the App Group container (ADR-048).
    public static func openDefault() throws -> NotesModel {
        let path = StoreLocation.defaultStore().path
        return NotesModel(store: try ChaozStore.open(path: path), path: path)
    }

    // MARK: The list

    /// Reads the tags and the list again from the store.
    public func reload() {
        tags = SidebarNode.tree(((try? store.tags()) ?? []).map(\.tag)).map(TagRow.init)
        let q = query.trimmingCharacters(in: .whitespaces)
        var ids: [String] = []
        var snippets: [String: String] = [:]
        if q.isEmpty {
            ids = (try? store.notes(filter: filter.filter(), limit: 500)) ?? []
        } else {
            // The list shows notes only: a match in an item of an outline shows its note.
            for h in (try? store.search(query: q, limit: 100, includeTrash: false)) ?? [] {
                guard let note = (try? store.noteOf(id: h.item)) ?? nil, snippets[note] == nil else { continue }
                ids.append(note)
                snippets[note] = h.snippet
            }
        }
        rows = ids.compactMap { id in
            guard let item = try? store.get(id: id) else { return nil }
            return Row(id: id, title: NotePreview.title(item.text), detail: snippets[id] ?? NotePreview.preview(item.text, limit: 160),
                       changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000))
        }
    }

    /// The list shows an edit soon, not at each key.
    private func scheduleReload() {
        listRefresh?.invalidate()
        listRefresh = Timer.scheduledTimer(withTimeInterval: 0.4, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.queue.sync {}
                self.reload()
                self.seenVersion = (try? self.store.dataVersion()) ?? self.seenVersion
                let store = self.store
                self.queue.async { try? store.maintain() }
            }
        }
    }

    // MARK: The open note

    private func open(_ id: String?) {
        saveChanges()
        queue.sync {}
        guard let id, var item = try? store.get(id: id) else {
            showsOutline = false
            editor.closeOutline()
            editor.open("", at: 0)
            editor.isEditable = false
            return
        }
        let stripped = NoteParts.strip(item.text)
        if stripped != item.text {
            _ = try? store.saveText(id: id, change: .replace(text: stripped))
            item.text = stripped
        }
        readOnly = (try? store.isReadOnly(id: id)) ?? false
        // A new or empty note opens for editing, a note with text for reading (as on the Mac).
        editor.setEditing(item.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        // A note with items is an outline (ADR-023).
        if hasOutline(id), let rows = try? store.outlineJson(id: id) {
            showsOutline = true
            editor.openOutline(rows)
            return
        }
        showsOutline = false
        editor.closeOutline()
        editor.isEditable = !readOnly
        editor.open(item.text, at: 0)
    }

    private func hasOutline(_ id: String) -> Bool {
        (try? store.children(parent: id).isEmpty) == false
    }

    /// Gives the changes of the editor to the queue, which saves them in order.
    public func saveChanges() {
        guard let id = selection, !showsOutline else { return }
        let changes = editor.takeChanges()
        guard !changes.isEmpty else { return }
        let store = store
        queue.async {
            for c in changes {
                _ = try? store.saveText(id: id, change: .splice(at: UInt32(c.at), delete: UInt32(c.delete), insert: c.insert))
            }
        }
    }

    /// Saves each change and waits for the saves: before the app goes to the background.
    public func flush() {
        saveChanges()
        queue.sync {}
    }

    // MARK: Commands

    /// A new empty note at the top, open for editing. A filter that would hide it goes back to
    /// All Notes.
    @discardableResult
    public func newNote() -> String? {
        saveChanges()
        guard let id = queue.sync(execute: { try? store.create(position: .firstIn(parent: rootId()), text: "") }) else { return nil }
        query = ""
        if !filter.showsNewNotes { filter = .all }
        reload()
        selection = id
        editor.focus()
        return id
    }

    /// Moves the open note to the trash.
    public func trashNote() {
        guard let id = selection else { return }
        saveChanges()
        queue.sync { _ = try? store.delete(id: id) }
        selection = nil
        reload()
    }

    /// Convert to Outline and back (ADR-023), as Shift-Command-O on the Mac.
    public func toggleOutline() {
        guard let id = selection, !readOnly else { return }
        saveChanges()
        queue.sync {}
        let done: (Any?) -> Void = { [weak self] _ in self?.scheduleReload() }
        if showsOutline {
            showsOutline = false
            editor.convertToText(done: done)
        } else if let rows = try? store.outlineJson(id: id) {
            showsOutline = true
            editor.convertToOutline(rows, done: done)
        }
    }

    /// A command of the Format menu of the Mac app.
    public func perform(_ command: EditorCommand) {
        editor.perform(command)
    }

    // MARK: Changes of other processes

    /// The share extension or the sync changed the store (F114, F113): the list, and the open
    /// note if it changed and the user does not edit it now.
    public func externalChange() {
        guard let v = try? store.dataVersion(), v != seenVersion else { return }
        seenVersion = v
        reload()
        guard let id = selection else { return }
        if showsOutline, let rows = try? store.outlineJson(id: id) {
            editor.reloadOutline(rows)
        } else if let item = try? store.get(id: id), item.text != editor.text {
            let sel = editor.selection
            if hasOutline(id), let rows = try? store.outlineJson(id: id) {
                showsOutline = true
                editor.openOutline(rows)
            } else {
                editor.open(item.text, at: min(sel.location, (item.text as NSString).length))
            }
        }
    }

    // MARK: NoteEditorDelegate

    public func editorTextDidChange(_ editor: any NoteEditor) {
        saveChanges()
        scheduleReload()
    }

    // MARK: WebOutlineDelegate

    public func outlineEdit(_ steps: String) throws -> [String] {
        let ids = try store.outlineEdit(steps: steps)
        scheduleReload()
        return ids
    }

    public func outlineRows() -> String? {
        guard showsOutline, let id = selection else { return nil }
        return try? store.outlineJson(id: id)
    }

    public func outlineChanged() {}

    public func outlineFailed(_ message: String) {
        NSLog("chaoz: the store refused a command of the outline: \(message)")
    }

    public func outlineOpen(_ id: String) {
        selection = id
    }
}
