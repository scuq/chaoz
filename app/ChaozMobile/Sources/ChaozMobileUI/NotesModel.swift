import ChaozCore
import ChaozEditor
import ChaozShared
import Foundation
import Observation
#if DEBUG
import SwiftUI
#endif

/// The notes of the iOS app (F112): the sidebar filter, the search, the list, and the open note in
/// the one editor of the app. It follows the loop of the Mac app (AppDelegate of ChaozApp): the
/// editor sends its changes as splices, and a serial queue saves them in order. The sync of
/// ChaozShared runs on the same store (F113).
@MainActor
@Observable
public final class NotesModel: NoteEditorDelegate, WebOutlineDelegate, SyncHost {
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
    /// The sync with the server. The app calls `sync.start()`; the tests do not.
    @ObservationIgnored public let sync: SyncController
    /// The local notifications of the tasks with a date (F115). The app starts them; the tests do not.
    @ObservationIgnored public let reminders = Reminders()
    /// The task that the next open shows: from a tap on a reminder.
    @ObservationIgnored private var place: ReminderTarget?
    @ObservationIgnored private let queue = DispatchQueue(label: "chaoz.save")
    @ObservationIgnored private var watcher: StoreWatcher?
    @ObservationIgnored private var seenVersion: UInt64 = 0
    @ObservationIgnored private var listRefresh: Timer?

    /// The sidebar entry that filters the list.
    public var filter: SidebarEntry = .all { didSet { if filter != oldValue { reload() } } }
    /// The search of the list; empty shows the notes of the filter.
    public var query = "" { didSet { if query != oldValue { reload() } } }
    /// The search of the sidebar over all notes, on the main page of the iPhone.
    public var sidebarQuery = "" { didSet { if sidebarQuery != oldValue { matches = search(sidebarQuery) } } }
    public private(set) var tags: [TagRow] = []
    public private(set) var rows: [Row] = []
    /// The notes that match `sidebarQuery`.
    public private(set) var matches: [Row] = []
    /// The open note. Setting it opens the note in the editor.
    public var selection: String? { didSet { if selection != oldValue { open(selection) } } }
    /// True while the editor shows the outline of the open note.
    public private(set) var showsOutline = false
    /// True if the open note cannot change: shared to read, or refused by the server.
    public private(set) var readOnly = false
    /// A problem of the sync for the user, or empty (SyncController.statusText).
    public private(set) var syncStatus = ""
    /// True while a sign-in is kept; the account sheet reads the rest from `sync`.
    public private(set) var signedIn = false

    /// - Parameter path: the store file, to see the writes of other processes; nil for none.
    public init(store: ChaozStore, path: String? = nil, editor: WebEditor? = nil, sync: SyncPlatform? = nil) {
        let editor = editor ?? WebEditor()
        self.store = store
        self.editor = editor
        self.sync = SyncController(platform: sync ?? .ios)
        editor.waits = false
        editor.delegate = self
        editor.outlineDelegate = self
        seenVersion = (try? store.dataVersion()) ?? 0
        if let path {
            watcher = StoreWatcher(store: path) { [weak self] in self?.externalChange() }
        }
        self.sync.host = self
        reload()
    }

    /// The model on the store of the app, in the App Group container (ADR-048), with the sync
    /// started.
    public static func openDefault() throws -> NotesModel {
        let path = StoreLocation.defaultStore().path
        let model = NotesModel(store: try ChaozStore.open(path: path), path: path)
        model.sync.start()
        // The delegate of the notifications must be there before the launch ends, so that a tap
        // on a reminder that started the app reaches it.
        model.reminders.onOpen = { [weak model] t in model?.openTask(t) }
        #if DEBUG
        // CHAOZ_SHOT: the screenshots of the listing (screenshotScene) ask for no permission.
        if ProcessInfo.processInfo.environment["CHAOZ_SHOT"] == nil { model.reminders.start() }
        #else
        model.reminders.start()
        #endif
        model.reminders.update(model.store)
        return model
    }

    #if DEBUG
    /// The screenshots of the App Store listing (app/ChaozMobile/AppStore/README.md), in Debug
    /// builds only, with CHAOZ_SHOT=1: CHAOZ_SHOT_SEARCH=word shows the search of the sidebar with that word, and
    /// CHAOZ_SHOT_OPEN=title opens the first note whose title starts with that text. The result is
    /// the column that the iPhone shows, or nil if neither variable is set.
    public func screenshotScene() -> NavigationSplitViewColumn? {
        let env = ProcessInfo.processInfo.environment
        if let word = env["CHAOZ_SHOT_SEARCH"] {
            sidebarQuery = word
            return .sidebar
        }
        if let title = env["CHAOZ_SHOT_OPEN"], let row = rows.first(where: { $0.title.hasPrefix(title) }) {
            selection = row.id
            return .detail
        }
        return nil
    }
    #endif

    // MARK: The list

    /// Reads the tags and the list again from the store.
    public func reload() {
        tags = SidebarNode.tree(((try? store.tags()) ?? []).map(\.tag)).map(TagRow.init)
        if query.trimmingCharacters(in: .whitespaces).isEmpty {
            rows = rows(((try? store.notes(filter: filter.filter(), limit: 500)) ?? []), snippets: [:])
        } else {
            rows = search(query)
        }
        if !sidebarQuery.isEmpty { matches = search(sidebarQuery) }
        // After each edit, sync, and write of the share extension: the plan of the reminders.
        reminders.update(store)
    }

    /// The notes of all notes that match a search, with the match as the detail. A match in an
    /// item of an outline shows its note.
    func search(_ query: String) -> [Row] {
        let q = query.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return [] }
        var ids: [String] = []
        var snippets: [String: String] = [:]
        for h in (try? store.search(query: q, limit: 100, includeTrash: false)) ?? [] {
            guard let note = (try? store.noteOf(id: h.item)) ?? nil, snippets[note] == nil else { continue }
            ids.append(note)
            snippets[note] = h.snippet
        }
        return rows(ids, snippets: snippets)
    }

    private func rows(_ ids: [String], snippets: [String: String]) -> [Row] {
        ids.compactMap { id in
            guard let item = try? store.get(id: id) else { return nil }
            return Row(id: id, title: NotePreview.title(item.text), detail: snippets[id] ?? NotePreview.preview(item.text, limit: 160),
                       changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000))
        }
    }

    /// Opens a match of the search of the sidebar: the list behind the note is All Notes.
    public func openMatch(_ id: String) {
        query = ""
        filter = .all
        selection = id
    }

    /// The list shows an edit soon, not at each key. The sync sends the edit after a pause.
    private func scheduleReload() {
        sync.changed()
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

    /// Opens the note of a reminder at its task (F115): the row of an outline, or the line of the
    /// task in a text note.
    public func openTask(_ t: ReminderTarget) {
        guard hasNote(t.note) else { return }
        place = t
        if selection == t.note { open(t.note) } else { selection = t.note }
    }

    private func open(_ id: String?) {
        let place = self.place
        self.place = nil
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
            let row = place.flatMap { $0.item != id ? $0.item : nil }
            editor.openOutline(rows, item: row)
            return
        }
        showsOutline = false
        editor.closeOutline()
        editor.isEditable = !readOnly
        editor.open(item.text, at: place.map { Self.location(of: $0.text, in: item.text) } ?? 0)
    }

    /// The start of the line with the task in a text, or 0 if the text does not have it.
    static func location(of task: String, in text: String) -> Int {
        guard !task.isEmpty else { return 0 }
        let t = text as NSString
        let r = t.range(of: task)
        return r.location == NSNotFound ? 0 : t.lineRange(for: NSRange(location: r.location, length: 0)).location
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
        sync.changed()
        return id
    }

    /// Moves a note to the trash: the open note if `id` is nil.
    public func trashNote(_ id: String? = nil) {
        guard let id = id ?? selection else { return }
        saveChanges()
        queue.sync { _ = try? store.delete(id: id) }
        if selection == id { selection = nil }
        reload()
        sync.changed()
    }

    /// True if a note is in the archive: the open note if `id` is nil.
    public func isArchived(_ id: String? = nil) -> Bool {
        guard let id = id ?? selection else { return false }
        return (try? store.flags(id: id))?.archived ?? false
    }

    /// Moves a note into the archive, or out of it (F119): the open note if `id` is nil. A note
    /// that leaves the list closes, as after Move to Trash.
    public func toggleArchived(_ id: String? = nil) {
        guard let id = id ?? selection else { return }
        saveChanges()
        let on = !isArchived(id)
        queue.sync { _ = try? store.setArchived(id: id, on: on) }
        reload()
        if selection == id, !rows.contains(where: { $0.id == id }) { selection = nil }
        sync.changed()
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
        reopen()
        // A note of the share extension goes to the server (F114).
        sync.changed()
    }

    /// A request of New Note from the widget, the control, or the Action button (F114), if one
    /// waits: a new note with the keyboard up.
    public func takeCaptureRequest() {
        guard CaptureRequests.take() else { return }
        // A note that the user left empty is the place for the capture, as on the Mac.
        if selection != nil, !showsOutline, editor.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            editor.setEditing(true)
            editor.focus()
        } else {
            newNote()
        }
    }

    /// Shows the open note again if the store has a different text or outline for it.
    private func reopen() {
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

    // MARK: SyncHost

    public var syncStore: ChaozStore? { store }

    public func flushEdits() {
        flush()
    }

    /// The sync merged the changes of the server: the list, and the open note if it changed.
    public func syncApplied(changed: [String]) {
        reload()
        if let id = selection, changed.contains(id) || !hasNote(id) {
            if hasNote(id) { reopen() } else { selection = nil }
        }
        seenVersion = (try? store.dataVersion()) ?? seenVersion
    }

    private func hasNote(_ id: String) -> Bool {
        (try? store.get(id: id)) != nil
    }

    public func syncStatusChanged() {
        syncStatus = sync.statusText
        signedIn = sync.signedIn
    }

    public func attachmentsArrived() {
        editor.refreshImages()
    }

    /// iOS has no status line for "Claude is editing" yet (F103 on the Mac).
    public func agentEditing(note: String) {}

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
