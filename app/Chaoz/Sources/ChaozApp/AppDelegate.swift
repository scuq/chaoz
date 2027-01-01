import AppKit
import UniformTypeIdentifiers
import ChaozCore
import ChaozEditor
import ChaozShared

/// The editor of text notes and outlines: the editor and the outline of the web client in a web
/// view (ADR-041, ADR-042). Its calls do not wait for the page.
@MainActor
private func makeNoteEditor() -> WebEditor {
    let editor = WebEditor()
    editor.waits = false
    return editor
}

/// The window: the sidebar with filters and tags, the list of notes, and the editor. Each change is saved in
/// the background; there is no save command (principle 2).
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NoteEditorDelegate {
    private var store: ChaozStore!
    /// Saves and index work run here, in order, never on the main thread.
    private let queue = DispatchQueue(label: "chaoz.store")
    private var window: NSWindow!
    fileprivate let editor = makeNoteEditor()
    private let list = NoteList()
    private let sidebar = Sidebar()
    private var split: NSSplitViewController!
    /// The visited notes, for Back and Forward (F025).
    private var history = NoteHistory()
    private var infoPopover: NSPopover?
    /// The mode of the keys and the view settings, under the editor (F026).
    private let statusLine = StatusLine()
    /// The help request of the open note, over the editor area (F036).
    private let helpBar = HelpBar()
    private var lastMode = KeyMode.note
    private var statusObservers: [Any] = []
    private var current: String?
    private var idle: Timer?
    private var listRefresh: Timer?
    private var seenVersion: UInt64 = 0
    private var appearance: NSKeyValueObservation?
    private var palette: Palette!
    private var settings = AppSettings.load()
    private var settingsWindow: SettingsWindow?
    /// The sync with the server (F031).
    let sync = SyncController(platform: .mac)
    /// Note › History of the open note (F034).
    private var historyWindow: HistoryWindow?
    /// Note › Share of the open note (F033).
    private var shareWindow: ShareWindow?
    /// Settings › AI Endpoints (F035).
    private var endpointsWindow: EndpointsWindow?
    /// A short message in the status line, for example after Save Version.
    private var flash: String?
    private var watcher: StoreWatcher?
    /// The notifications of the reminders of tasks (F106).
    private let reminders = Reminders()
    /// The editor area: the text of the note, or its outline (F018), both in the web view.
    private let area = NSView(frame: NSRect(x: 0, y: 0, width: 800, height: 760))
    /// The first display is over: a note with items opens as an outline. Before it, the text shows,
    /// so the user can type at once (principle 1).
    private var readyForOutline = false
    private var keyObservers: [Any] = []
    /// The outline of the current note shows, not its text.
    var outlineShowing: Bool { editor.showsOutline }

    func applicationDidFinishLaunching(_ notification: Notification) {
        Measure.lap("launched")
        // CHAOZ_STORE selects a different store, for example the one of the benchmarks.
        let path = ProcessInfo.processInfo.environment["CHAOZ_STORE"] ?? StoreLocation.defaultStore().path
        do {
            store = try ChaozStore.open(path: path)
        } catch {
            NSAlert(error: error).runModal()
            NSApp.terminate(nil)
            return
        }
        list.onSelect = { [weak self] id in self?.show(id) }
        list.thumbnail = { [weak self] hash in self?.attachmentImage(hash) }
        editor.attachmentFile = { [weak self] hash in
            self?.store?.attachmentPath(hash: hash).map { URL(fileURLWithPath: $0) }
        }
        list.onSearch = { [weak self] query in self?.reloadList(query: query) }
        sidebar.onSelect = { [weak self] _ in
            guard let self else { return }
            self.list.clearSearch()
            self.reloadList(query: "")
        }
        editor.delegate = self
        editor.outlineDelegate = self
        apply(settings)

        split = NSSplitViewController()
        let side = NSSplitViewItem(sidebarWithViewController: sidebar)
        side.minimumThickness = 150
        side.maximumThickness = 320
        let notes = NSSplitViewItem(contentListWithViewController: list)
        notes.minimumThickness = 180
        notes.maximumThickness = 480
        let main = NSViewController()
        let text = editor.view
        text.translatesAutoresizingMaskIntoConstraints = false
        area.addSubview(text)
        NSLayoutConstraint.activate([
            text.topAnchor.constraint(equalTo: area.topAnchor),
            text.leadingAnchor.constraint(equalTo: area.leadingAnchor),
            text.trailingAnchor.constraint(equalTo: area.trailingAnchor),
            text.bottomAnchor.constraint(equalTo: area.bottomAnchor),
        ])
        // The help bar over the editor area, and the editor area over the status line.
        let column = NSView()
        area.translatesAutoresizingMaskIntoConstraints = false
        statusLine.translatesAutoresizingMaskIntoConstraints = false
        helpBar.translatesAutoresizingMaskIntoConstraints = false
        helpBar.onEnd = { [weak self] in self?.endHelpRequest() }
        helpBar.onShowChanges = { [weak self] versions in self?.showHistory(select: versions.first) }
        column.addSubview(helpBar)
        column.addSubview(area)
        column.addSubview(statusLine)
        NSLayoutConstraint.activate([
            helpBar.topAnchor.constraint(equalTo: column.safeAreaLayoutGuide.topAnchor),
            helpBar.leadingAnchor.constraint(equalTo: column.leadingAnchor),
            helpBar.trailingAnchor.constraint(equalTo: column.trailingAnchor),
            area.topAnchor.constraint(equalTo: helpBar.bottomAnchor),
            area.leadingAnchor.constraint(equalTo: column.leadingAnchor),
            area.trailingAnchor.constraint(equalTo: column.trailingAnchor),
            area.bottomAnchor.constraint(equalTo: statusLine.topAnchor),
            statusLine.leadingAnchor.constraint(equalTo: column.leadingAnchor),
            statusLine.trailingAnchor.constraint(equalTo: column.trailingAnchor),
            statusLine.bottomAnchor.constraint(equalTo: column.bottomAnchor),
        ])
        main.view = column
        let content = NSSplitViewItem(viewController: main)
        content.minimumThickness = 280
        split.addSplitViewItem(side)
        split.addSplitViewItem(notes)
        split.addSplitViewItem(content)

        let initialSize = NSSize(width: 1180, height: 680)
        window = NSWindow(contentRect: NSRect(origin: .zero, size: initialSize),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                          backing: .buffered, defer: false)
        window.title = "chaoz"
        window.titleVisibility = .hidden
        // Closing the window hides it: the app keeps running for the global keys (F010).
        window.isReleasedWhenClosed = false
        window.backgroundColor = Noir.background
        window.titlebarAppearsTransparent = true
        let toolbar = NSToolbar(identifier: "chaoz.main")
        toolbar.delegate = self
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization = false
        window.toolbar = toolbar
        window.toolbarStyle = .unified
        // The content view controller sets the window to the size of its view. So the view gets
        // its size first, and the window lays out once. A saved frame below the minimum does not count.
        split.view.setFrameSize(initialSize)
        window.contentViewController = split
        let minimum = NSSize(width: 460, height: 280)
        window.contentMinSize = minimum
        window.center()
        if window.setFrameUsingName("chaoz.main"),
           window.frame.width < minimum.width || window.frame.height < minimum.height {
            window.setContentSize(initialSize)
            window.center()
        }
        window.setFrameAutosaveName("chaoz.main")
        statusObservers.append(window.observe(\.firstResponder, options: [.new]) { [weak self] _, _ in
            DispatchQueue.main.async { self?.updateStatus() }
        })
        // The columns keep the widths the user gives them; the first start gives the sidebar 200
        // points and the note list 280.
        if UserDefaults.standard.object(forKey: "NSSplitView Subview Frames chaoz.columns") == nil {
            split.splitView.setPosition(200, ofDividerAt: 0)
            split.splitView.setPosition(480, ofDividerAt: 1)
        }
        split.splitView.autosaveName = "chaoz.columns"
        window.makeKeyAndOrderFront(nil)
        for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
            keyObservers.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.updateStatus() }
            })
        }

        palette = Palette(model: PaletteModel(menu: NSApp.mainMenu ?? NSMenu()) { [weak self] q in
            self?.paletteNotes(q) ?? []
        })
        palette.onOpenNote = { [weak self] n in self?.show(n.id, at: n.position, length: n.length) }

        appearance = NSApp.observe(\.effectiveAppearance, options: [.initial]) { [weak self] app, _ in
            let dark = app.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            MainActor.assumeIsolated {
                self?.editor.theme = dark ? .dark : .light
            }
        }
        seenVersion = (try? store.dataVersion()) ?? 0
        // Only the newest note before the user can type; the list follows after the first display.
        if let first = (try? store.recentNotes(limit: 1))?.first { show(first) } else { newNote(nil) }
        Measure.lap("note")
        NSApp.activate()
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            // The window is on the screen and the editor takes keys: the user can type.
            self.window.displayIfNeeded()
            if Measure.startup {
                print(String(format: "startup_ms=%.1f", Measure.msSinceProcessStart()))
                fflush(stdout)
                exit(0)
            }
            // The list and the watcher after the first display, not before it.
            DispatchQueue.main.async {
                // The snapshot mode runs next to the app of the user on a store of examples:
                // no global key, and no sync, which would send the examples to the account.
                let snapshot = Measure.snapshotFolder != nil
                if !snapshot {
                    GlobalKeys.shared.onPress = { [weak self] _ in self?.capture(nil) }
                    GlobalKeys.shared.register(self.settings.captureKeys)
                }
                self.readyForOutline = true
                if let id = self.current, !self.outlineShowing, self.hasOutline(id) { self.showOutline() }
                self.reloadList(query: "")
                self.watcher = StoreWatcher(store: path) { [weak self] in self?.externalChange() }
                if !snapshot {
                    self.reminders.onOpen = { [weak self] target in
                        guard let self else { return }
                        NSApp.activate()
                        self.window.makeKeyAndOrderFront(nil)
                        self.show(target.note)
                    }
                    self.reminders.start()
                    self.reminders.update(self.store)
                }
                if !snapshot {
                    self.sync.host = self
                    self.sync.start()
                }
                // The pictures after the outline mode is ready.
                if let dir = Measure.snapshotFolder {
                    DispatchQueue.main.async { self.snapshots(to: dir) }
                }
            }
        }
    }

    private func apply(_ s: AppSettings) {
        NSApp.appearance = s.appearance
        editor.reading = s.reading
        updateStatus()
    }

    /// Pictures of the screens in both themes, for the review of principle 6.
    private func snapshots(to dir: String) {
        func settle() { RunLoop.current.run(until: Date().addingTimeInterval(0.4)) }
        reloadList(query: "")
        let outline = ((try? store.notes(filter: sidebar.selected.filter(), limit: 500)) ?? []).first { hasOutline($0) }
        for (name, look) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
            NSApp.appearance = NSAppearance(named: look)
            settle()
            Measure.snapshot(window, to: "\(dir)/main-\(name).png")
            palette.open(over: window)
            palette.type("a")
            settle()
            Measure.snapshot(palette.window, to: "\(dir)/palette-\(name).png")
            palette.close()
            openSettings(nil)
            settle()
            if let w = settingsWindow?.window { Measure.snapshot(w, to: "\(dir)/settings-\(name).png") }
            settingsWindow?.window.orderOut(nil)
        }
        // The first note with an outline, in the outline mode (F018).
        if let outline {
            show(outline)
            for (name, look) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
                NSApp.appearance = NSAppearance(named: look)
                settle()
                Measure.snapshot(window, to: "\(dir)/outline-\(name).png")
            }
        }
        exit(0)
    }

    /// The app stays when its window closes, so that the global keys work (F010).
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    /// A click on the icon in the Dock shows the window again.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if !flag { window.makeKeyAndOrderFront(nil) }
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        saveChanges()
        queue.sync {}
    }

    /// A change from the command-line tool shows when the app becomes active, and when the
    /// store file changes.
    func applicationDidBecomeActive(_ notification: Notification) { externalChange() }

    private func externalChange() {
        guard let store, let v = try? store.dataVersion(), v != seenVersion else { return }
        seenVersion = v
        refreshFromStore()
    }

    /// Shows the store as it is now: the list, and the open note if it changed.
    private func refreshFromStore() {
        guard let store else { return }
        reloadList(query: list.query)
        if outlineShowing, let id = current, let rows = try? store.outlineJson(id: id) {
            editor.reloadOutline(rows)
        } else if let id = current, let item = try? store.get(id: id) {
            let sel = editor.selection
            if hasOutline(id) {
                showOutline()
            } else if item.text != editor.text {
                editor.open(item.text, at: min(sel.location, (item.text as NSString).length))
            }
        }
    }

    // MARK: Notes

    /// Opens the note, at a match if `length` is not 0, with the match selected.
    private func show(_ id: String, at position: Int = 0, length: Int = 0) {
        guard id != current || length > 0 else { return }
        defer { if let c = current { history.visit(c) } }
        saveChanges()
        // A match in an item of an outline opens the outline, with the match in the row of the item.
        if length > 0, let outline = NoteMode.outlineAncestor(of: id, parent: { [store] in (try? store?.get(id: $0))?.parent }) {
            queue.sync {}
            current = outline
            list.select(outline)
            showOutline(focus: id, at: position, length: length)
            return
        }
        // Wait for the saves in the queue, then read the note.
        guard var item = queue.sync(execute: { try? store.get(id: id) }) else { return }
        current = id
        list.select(id)
        // The marker lines of ADR-022 go (ADR-023).
        let stripped = NoteParts.strip(item.text)
        if stripped != item.text {
            queue.sync { _ = try? store.saveText(id: id, change: .replace(text: stripped)) }
            item.text = stripped
        }
        // A note opens for reading; a new or empty note opens for editing.
        editor.setEditing(item.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        // A note with items is an outline (ADR-023).
        if readyForOutline, hasOutline(id) {
            showOutline(at: position, length: length)
            return
        }
        hideOutline()
        // The images of the inbox of nyx24 come only with Sync Images (F127).
        if (try? store.isInbox(note: id)) != true { sync.fetchMissingAttachments(of: id) }
        editor.isEditable = !((try? store.isReadOnly(id: id)) ?? false)
        editor.open(item.text, at: position)
        if length > 0 { editor.selection = EditorSelection(location: position, length: length) }
        editor.focus()
    }

    // MARK: Outline mode (F018)

    /// Shows the outline of the current note in the editor area, with the cursor in the item
    /// `focus`, else in the first item; with a match selected if `length` is not 0.
    private func hasOutline(_ id: String) -> Bool {
        (try? store.children(parent: id).isEmpty) == false
    }

    private func showOutline(focus: String? = nil, at position: Int = 0, length: Int = 0) {
        guard let id = current else { return }
        saveChanges()
        queue.sync {}
        guard let rows = try? store.outlineJson(id: id) else { return }
        // A match in the note text shows in the title row.
        editor.openOutline(rows, item: focus ?? (length > 0 ? id : nil), at: position, length: length)
        window.makeFirstResponder(editor.webView)
        updateStatus()
    }

    private func hideOutline() {
        editor.closeOutline()
        updateStatus()
    }

    /// Shift-Command-O converts the note (ADR-023): in a text note, the lines after the title
    /// become items, or an empty first item comes; in an outline, the items become list lines
    /// after the text and go to the trash. The page does it, with the code of the web client.
    @objc func toggleOutline(_ sender: Any?) {
        guard let id = current else { return }
        saveChanges()
        queue.sync {}
        let done: (Any?) -> Void = { [weak self] _ in
            self?.scheduleListRefresh()
            self?.updateStatus()
        }
        if outlineShowing {
            editor.convertToText(done: done)
        } else if let rows = try? store.outlineJson(id: id) {
            editor.convertToOutline(rows, done: done)
            window.makeFirstResponder(editor.webView)
        }
    }

    private func openAsNote(_ id: String) {
        show(id)
    }

    /// The parent of the current note opens as an outline, with the cursor in the note.
    @objc func backToOutline(_ sender: Any?) {
        guard let id = current, let parent = parentNote(of: id) else { return }
        saveChanges()
        current = parent
        list.select(parent)
        showOutline(focus: id)
    }

    private func parentNote(of id: String) -> String? {
        guard let p = (try? store.get(id: id))?.parent, p != rootId() else { return nil }
        return p
    }


    /// The notes of the palette: the newest for an empty query, else the core search.
    private func paletteNotes(_ query: String) -> [PaletteModel.Note] {
        if query.trimmingCharacters(in: .whitespaces).isEmpty {
            let ids = (try? store.recentNotes(limit: 20)) ?? []
            return ids.compactMap { id in
                guard let item = try? store.get(id: id) else { return nil }
                return PaletteModel.Note(id: id, title: Self.title(item.text), detail: Self.second(item.text))
            }
        }
        let hits = (try? store.search(query: query, limit: 30, includeTrash: false)) ?? []
        return hits.compactMap { h in
            guard let item = try? store.get(id: h.item) else { return nil }
            return PaletteModel.Note(id: h.item, title: Self.title(item.text), detail: h.snippet,
                                     position: Int(h.position), length: Int(h.length))
        }
    }

    private func reloadList(query: String) {
        let q = query.trimmingCharacters(in: .whitespaces)
        let ids: [String]
        var snippets: [String: String] = [:]
        // The list shows notes only: a change or a match in an item of an outline shows its note.
        sidebar.showTags(((try? store.tags()) ?? []).map(\.tag))
        if q.isEmpty {
            ids = (try? store.notes(filter: sidebar.selected.filter(), limit: 500)) ?? []
        } else {
            // Game Builds searches only the game data notes, which the other views hide (ADR-050).
            let hits = (sidebar.selected == .gameBuilds
                ? try? store.searchGame(query: query, limit: 100)
                : try? store.search(query: query, limit: 100, includeTrash: false)) ?? []
            var notes: [String] = []
            for h in hits {
                guard let note = (try? store.noteOf(id: h.item)) ?? nil, snippets[note] == nil else { continue }
                notes.append(note)
                snippets[note] = h.snippet
            }
            ids = notes
        }
        let rows: [NoteList.Row] = ids.compactMap { id in
            guard let item = try? store.get(id: id) else { return nil }
            return NoteList.Row(id: id, title: Self.title(item.text), detail: snippets[id] ?? NotePreview.preview(item.text),
                                changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000),
                                images: NotePreview.imageHashes(item.text),
                                shared: NoteList.sharedText((try? store.shareMark(note: id)) ?? nil),
                                request: HelpText.mark((try? store.requestState(note: id)) ?? nil))
        }
        list.show(rows, selected: current)
        reminders.update(store)
    }

    static func title(_ text: String) -> String { NotePreview.title(text) }

    static func second(_ text: String) -> String { NotePreview.preview(text, limit: 120) }

    /// Gives the changes of the editor to the queue, which saves them in order.
    private func saveChanges() {
        guard let id = current else { return }
        let changes = editor.takeChanges()
        if changes.isEmpty { return }
        let store = store!
        queue.async {
            for c in changes {
                try? store.saveText(id: id, change: .splice(at: UInt32(c.at), delete: UInt32(c.delete), insert: c.insert))
            }
        }
    }

    // MARK: NoteEditorDelegate

    func editorTextDidChange(_ editor: any NoteEditor) {
        saveChanges()
        scheduleListRefresh()
    }

    /// The note list shows the change soon; the index work waits until the user is idle.
    private func scheduleListRefresh() {
        sync.changed()
        listRefresh?.invalidate()
        listRefresh = Timer.scheduledTimer(withTimeInterval: 0.4, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.queue.sync {}
                self.reloadList(query: self.list.query)
                self.seenVersion = (try? self.store.dataVersion()) ?? self.seenVersion
            }
        }
        // Index work when the user is idle (ADR-037).
        idle?.invalidate()
        idle = Timer.scheduledTimer(withTimeInterval: 2, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let store = self?.store else { return }
                self?.queue.async { try? store.maintain() }
            }
        }
    }

    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool {
        if key == .escape {
            list.focus()
            return true
        }
        return false
    }

    // MARK: Menu actions

    @objc func newNote(_ sender: Any?) {
        saveChanges()
        guard let id = queue.sync(execute: { try? store.create(position: .firstIn(parent: rootId()), text: "") }) else { return }
        list.clearSearch()
        // A filter that would hide the new note goes back to All Notes.
        if !sidebar.selected.showsNewNotes { sidebar.select(.all) }
        reloadList(query: "")
        show(id)
    }

    /// Quick capture (F010): the window in front with an empty note and the cursor in it, from
    /// any app. An empty note that is open already is used again, so no empty notes collect.
    @objc func capture(_ sender: Any?) {
        NSApp.activate()
        if palette.isOpen { palette.close() }
        if window.isMiniaturized { window.deminiaturize(nil) }
        window.makeKeyAndOrderFront(nil)
        if current != nil, !outlineShowing, editor.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            editor.focus()
        } else {
            newNote(nil)
        }
    }

    @objc func findNotes(_ sender: Any?) { list.focusSearch() }

    @objc func openPalette(_ sender: Any?) {
        saveChanges()
        if palette.isOpen { palette.close() } else { palette.open(over: window) }
    }

    @objc func focusEditor() { editor.focus() }

    @objc func deleteNote(_ sender: Any?) {
        guard let id = current else { return }
        saveChanges()
        queue.sync { _ = try? store.delete(id: id) }
        current = nil
        reloadList(query: list.query)
        if let next = list.ids.first { show(next) } else { newNote(nil) }
    }

    @objc func togglePinned(_ sender: Any?) {
        guard let id = current, let f = try? store.flags(id: id) else { return }
        queue.sync { _ = try? store.setPinned(id: id, on: !f.pinned) }
        reloadList(query: list.query)
    }

    @objc func toggleArchived(_ sender: Any?) {
        guard let id = current, let f = try? store.flags(id: id) else { return }
        saveChanges()
        queue.sync { _ = try? store.setArchived(id: id, on: !f.archived) }
        reloadList(query: list.query)
    }

    /// Moves the note from the trash back to where it was.
    @objc func putBack(_ sender: Any?) {
        guard let id = current else { return }
        queue.sync { _ = try? store.restore(id: id) }
        reloadList(query: list.query)
    }

    @objc func bold(_ sender: Any?) { editor.perform(.bold) }
    @objc func italic(_ sender: Any?) { editor.perform(.italic) }
    @objc func code(_ sender: Any?) { editor.perform(.code) }
    @objc func link(_ sender: Any?) { editor.perform(.link) }
    @objc func heading(_ sender: NSMenuItem) { editor.perform(.heading(sender.tag)) }
    @objc func bulletList(_ sender: Any?) { editor.perform(.bulletList) }
    @objc func table(_ sender: Any?) { editor.perform(.table) }

    @objc func exportMarkdown(_ sender: Any?) { export(ext: "md") }
    @objc func exportOPML(_ sender: Any?) { export(ext: "opml") }

    /// Export as PDF (F095): the core typesets the note, with a table of contents, bookmarks, and
    /// page numbers, in the background. The save panel shows at once; a progress panel shows while
    /// the PDF is made, and the status line tells when it is done (F103).
    @objc func exportPDF(_ sender: Any?) {
        guard let id = current, let item = try? store.get(id: id) else { return }
        saveChanges()
        let panel = NSSavePanel()
        panel.nameFieldStringValue = NotePreview.title(item.text).replacingOccurrences(of: "/", with: "-") + ".pdf"
        panel.allowedContentTypes = [.pdf]
        presentSave(panel) { [weak self] url in
            guard let self, let store = self.store else { return }
            let progress = self.showProgress("Exporting “\(url.lastPathComponent)”…")
            let queue = self.queue
            DispatchQueue.global(qos: .userInitiated).async {
                // The saves of the editor first, so that the PDF has each edit.
                queue.sync {}
                let result = Result { try store.exportPdf(note: id, path: url.path) }
                DispatchQueue.main.async {
                    progress.close()
                    self.exported(result.map { _ in () }, url)
                }
            }
        }
    }

    /// Export (F017): the note with its outline to a file that the user picks. The page makes the
    /// file, with the code of the web client.
    private func export(ext: String) {
        guard let id = current else { return }
        saveChanges()
        queue.sync {}
        guard let rows = try? store.outlineJson(id: id), let item = try? store.get(id: id) else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = NotePreview.title(item.text).replacingOccurrences(of: "/", with: "-") + "." + ext
        presentSave(panel) { [weak self] url in
            self?.editor.export(rows, as: ext) { text in
                let result = Result { () throws -> Void in
                    guard let text else { throw ChaozError.Storage(message: "the editor gave no text") }
                    try text.write(to: url, atomically: true, encoding: .utf8)
                }
                DispatchQueue.main.async { self?.exported(result, url) }
            }
        }
    }

    /// Shows a save panel at once (F103): as a sheet on the window when the window shows and has
    /// no sheet, else as a panel of its own. Before, a sheet on a hidden window or behind a
    /// different sheet showed only much later.
    private func presentSave(_ panel: NSSavePanel, then: @escaping (URL) -> Void) {
        NSApp.activate()
        let done: (NSApplication.ModalResponse) -> Void = { response in
            guard response == .OK, let url = panel.url else { return }
            then(url)
        }
        if window.isVisible, !window.isMiniaturized, window.attachedSheet == nil {
            window.makeKeyAndOrderFront(nil)
            panel.beginSheetModal(for: window, completionHandler: done)
        } else {
            panel.begin(completionHandler: done)
        }
    }

    /// A small panel with a spinning indicator and a text, while a long export runs.
    private func showProgress(_ text: String) -> NSPanel {
        let p = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 320, height: 64), styleMask: [.titled, .hudWindow, .utilityWindow], backing: .buffered, defer: false)
        p.title = "Export"
        p.isFloatingPanel = true
        p.hidesOnDeactivate = false
        let spinner = NSProgressIndicator()
        spinner.style = .spinning
        spinner.controlSize = .small
        spinner.isIndeterminate = true
        spinner.startAnimation(nil)
        let label = NSTextField(labelWithString: text)
        label.lineBreakMode = .byTruncatingMiddle
        let row = NSStackView(views: [spinner, label])
        row.spacing = 10
        row.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        p.contentView = row
        if window.isVisible {
            let f = window.frame
            p.setFrameOrigin(NSPoint(x: f.midX - 160, y: f.midY))
        } else {
            p.center()
        }
        p.orderFront(nil)
        return p
    }

    /// The end of an export: an alert for an error, else a short text in the status line and
    /// the file in the Finder on a click of the alert.
    private func exported(_ result: Result<Void, Error>, _ url: URL) {
        switch result {
        case .success:
            showFlash("Exported \(url.lastPathComponent)")
        case .failure(let e):
            let alert = NSAlert()
            alert.alertStyle = .warning
            alert.messageText = "The export failed"
            alert.informativeText = "\(e)"
            if window.isVisible, window.attachedSheet == nil { alert.beginSheetModal(for: window) } else { alert.runModal() }
        }
    }

    /// Sync Now (F103): sends the edits of this Mac and gets the changes of the server, then shows
    /// the open note as the store has it.
    @objc func syncNow(_ sender: Any?) {
        runSync(done: nil)
    }

    func runSync(done: (() -> Void)?) {
        showFlash("Syncing…")
        sync.syncNow { [weak self] in
            guard let self else { return }
            self.refreshFromStore()
            self.showFlash(self.sync.statusText.isEmpty ? "Synced" : self.sync.statusText)
            done?()
        }
    }

    /// Back Up All Notes (F079): all notes that are not in the trash, the archive, and their
    /// attachments as one zip file that the user picks. The core writes it in the background.
    @objc func backUpAllNotes(_ sender: Any?) {
        saveChanges()
        queue.sync {}
        let panel = NSSavePanel()
        let day = ISO8601DateFormatter.string(from: Date(), timeZone: .current, formatOptions: [.withFullDate])
        panel.nameFieldStringValue = "chaoz-backup-\(day).zip"
        panel.allowedContentTypes = [.zip]
        panel.beginSheetModal(for: window) { [weak self] response in
            guard response == .OK, let url = panel.url, let self, let store = self.store else { return }
            DispatchQueue.global(qos: .userInitiated).async {
                let result = Result { try store.backup(path: url.path) }
                DispatchQueue.main.async { self.backupDone(result, url) }
            }
        }
    }

    private func backupDone(_ result: Result<BackupInfo, Error>, _ url: URL) {
        let alert = NSAlert()
        switch result {
        case .success(let b):
            alert.messageText = "Backup Complete"
            let size = ByteCountFormatter.string(fromByteCount: Int64(b.bytes), countStyle: .file)
            var info = "\(b.notes) notes and \(b.attachments) attachments, \(size), in \(url.lastPathComponent)."
            if b.missing > 0 { info += " \(b.missing) attachments are not on this Mac yet and are not in the backup." }
            alert.informativeText = info
            alert.addButton(withTitle: "OK")
            alert.addButton(withTitle: "Show in Finder")
        case .failure(let e):
            alert.alertStyle = .warning
            alert.messageText = "The backup failed"
            alert.informativeText = "\(e)"
        }
        alert.beginSheetModal(for: window) { r in
            if r == .alertSecondButtonReturn { NSWorkspace.shared.activateFileViewerSelecting([url]) }
        }
    }

    /// A command of the Outline menu: its name in web/app/src/lib/outlinekeys.js.
    @objc func outlineCommand(_ sender: NSMenuItem) {
        guard let name = sender.representedObject as? String else { return }
        editor.outlineCommand(name)
    }

    @objc func goBack(_ sender: Any?) { if let id = history.back(valid: noteExists) { show(id) } }
    @objc func goForward(_ sender: Any?) { if let id = history.forward(valid: noteExists) { show(id) } }

    @objc func navigate(_ sender: NSToolbarItemGroup) {
        if sender.selectedIndex == 0 { goBack(sender) } else { goForward(sender) }
    }

    private func noteExists(_ id: String) -> Bool { (try? store.get(id: id)) != nil }

    /// The mode from the view with the keys; the last mode, dim, while the keys are elsewhere.
    private func keyMode() -> (KeyMode, Bool) {
        guard let window, let fr = window.firstResponder as? NSView else { return (lastMode, false) }
        if fr.isDescendant(of: editor.view) {
            guard outlineShowing else { return (.note, true) }
            return (editor.outlineMode.editing ? .outlineEdit : .outlineCommand, true)
        }
        return (lastMode, false)
    }

    func updateStatus() {
        guard window != nil else { return }
        let (mode, active) = keyMode()
        if active { lastMode = mode }
        statusLine.show(mode: mode, active: active && window.isKeyWindow, hidesMarkdown: settings.hidesMarkdown,
                        hidesDone: editor.outlineMode.hidesDone, outline: outlineShowing,
                        pending: editor.outlineMode.pending, note: statusNote)
        updateHelpBar()
    }

    /// The text before the view settings: a read-only note, and a problem of the sync.
    private var statusNote: String {
        var parts: [String] = []
        if let flash { parts.append(flash) }
        if let id = current, let mark = (try? store?.shareMark(note: id)) ?? nil {
            parts.append(mark.role == .owner ? NoteList.sharedText(mark) : "Shared by \(mark.owner)")
        }
        if let id = current, (try? store?.isReadOnly(id: id)) == true { parts.append("Read-only") }
        if let id = current, let e = sync.editingText(note: historyNote ?? id) { parts.append(e) }
        let s = sync.statusText
        if !s.isEmpty { parts.append(s) }
        return parts.joined(separator: "  ·  ")
    }

    /// The counts and dates of the note, in a popover under the info button.
    @objc func showInfo(_ sender: Any?) {
        if let p = infoPopover, p.isShown { p.close(); return }
        guard let id = current, let item = try? store.get(id: id) else { return }
        saveChanges()
        let text = outlineShowing ? item.text : editor.text
        let p = NSPopover()
        p.behavior = .transient
        let info = NoteInfo(text: text,
                            created: Date(timeIntervalSince1970: Double(item.createdMs) / 1000),
                            changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000))
        if sync.signedIn {
            info.lastSync = { [weak self] in self?.sync.lastSync }
            info.syncNow = { [weak self] done in self?.runSync(done: done) }
        }
        p.contentViewController = info
        if let tb = window.toolbar?.items.first(where: { $0.itemIdentifier == .info }) {
            p.show(relativeTo: tb)
        } else if let v = window.contentView {
            p.show(relativeTo: NSRect(x: v.bounds.maxX - 40, y: v.bounds.maxY - 10, width: 1, height: 1), of: v, preferredEdge: .minY)
        }
        infoPopover = p
    }
    /// In the outline, Task and Done / Open change the task state of the items (F016).
    @objc func task(_ sender: Any?) {
        editor.perform(.task)
    }
    @objc func toggleDone(_ sender: Any?) {
        editor.perform(.toggleDone)
    }
    /// Done with Note (F091): the task is done, and the cursor goes into its done note.
    @objc func doneNote(_ sender: Any?) {
        editor.perform(.doneNote)
    }
    /// Show Done Notes (F091): the done notes of all tasks show, or hide behind a mark.
    @objc func toggleDoneNotes(_ sender: Any?) {
        change { $0.showsDoneNotes.toggle() }
    }
    /// Show Format Bar (F096): the bar of the common commands at the bottom of a text note.
    @objc func toggleFormatBar(_ sender: Any?) {
        change { $0.showsFormatBar.toggle() }
    }
    @objc func toggleHideMarkdown(_ sender: NSMenuItem) {
        change { $0.hidesMarkdown.toggle() }
    }

    /// The About window with the version of the app, its build number, and the version of the
    /// core (ADR-032).
    @objc func showAbout(_ sender: Any?) {
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "none"
        NSApp.orderFrontStandardAboutPanel(options: [.version: "build \(build), core \(coreVersion())"])
    }

    @objc func openSettings(_ sender: Any?) {
        if settingsWindow == nil {
            let manage = NSButton(title: "Manage AI Endpoints…", target: self, action: #selector(showEndpoints(_:)))
            let w = SettingsWindow(settings: settings, account: AccountRow(sync: sync), endpoints: manage)
            w.onChange = { [weak self] s in
                guard let self else { return }
                if s.captureKeys != self.settings.captureKeys { GlobalKeys.shared.register(s.captureKeys) }
                self.settings = s
                self.apply(s)
            }
            w.onRecording = { on in if on { GlobalKeys.shared.suspend() } else { GlobalKeys.shared.resume() } }
            settingsWindow = w
        }
        settingsWindow?.show()
    }

    /// Changes the settings from a menu command; the settings window shows the change.
    private func change(_ f: (inout AppSettings) -> Void) {
        var s = settings
        f(&s)
        settings = s
        s.save()
        apply(s)
        settingsWindow?.settings = s
    }

    /// Aa › Font (F071).
    @objc func chooseFont(_ sender: NSMenuItem) {
        guard let f = (sender.representedObject as? String).flatMap(ReadingFont.init(rawValue:)) else { return }
        change { $0.font = f }
    }

    @objc func bigger(_ sender: Any?) { change { $0.fontSize = min(28, $0.fontSize + 1) } }
    @objc func smaller(_ sender: Any?) { change { $0.fontSize = max(11, $0.fontSize - 1) } }
}

extension AppDelegate: NSMenuItemValidation {
    /// The check mark of the switches in the menus.
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if item.action == #selector(toggleFormatBar(_:)) {
            item.state = settings.showsFormatBar ? .on : .off
            return true
        }
        if item.action == #selector(toggleDoneNotes(_:)) {
            item.state = settings.showsDoneNotes ? .on : .off
            return true
        }
        if item.action == #selector(toggleHideMarkdown(_:)) {
            item.state = editor.reading.hidesMarkdown ? .on : .off
        }
        if item.action == #selector(chooseFont(_:)) {
            item.state = item.representedObject as? String == settings.font.rawValue ? .on : .off
            return true
        }
        if item.action == #selector(toggleOutline(_:)) {
            item.title = outlineShowing ? "Convert to Text" : "Convert to Outline"
            return current != nil
        }
        if item.action == #selector(togglePinned(_:)) || item.action == #selector(toggleArchived(_:)) {
            guard let id = current, let f = try? store.flags(id: id), (try? store.inTrash(id: id)) == false else { return false }
            if item.action == #selector(togglePinned(_:)) {
                item.title = f.pinned ? "Unpin Note" : "Pin Note"
            } else {
                item.title = f.archived ? "Move Out of the Archive" : "Archive Note"
            }
            return true
        }
        if item.action == #selector(syncNow(_:)) { return sync.signedIn }
        if item.action == #selector(syncCaptureImages(_:)) {
            return sync.signedIn && current.map { (try? store.isInbox(note: $0)) == true } == true
        }
        if item.action == #selector(exportMarkdown(_:)) || item.action == #selector(exportOPML(_:)) || item.action == #selector(exportPDF(_:)) { return current != nil }
        if item.action == #selector(saveVersion(_:)) {
            return sync.signedIn && historyNote.map { (try? store.isReadOnly(id: $0)) != true } == true
        }
        if item.action == #selector(showHistory(_:)) { return sync.signedIn && historyNote != nil }
        if item.action == #selector(undoAIChange(_:)) {
            let agent = historyNote.flatMap { (try? store.lastAgentChange(note: $0)) ?? nil }
            item.title = HelpText.undoTitle(agent)
            return agent != nil
        }
        if item.action == #selector(askAI(_:)) {
            guard let note = historyNote else { return false }
            return (try? store.isReadOnly(id: note)) != true && (try? store.inTrash(id: note)) == false
        }
        if item.action == #selector(shareNote(_:)) { return sync.signedIn && historyNote != nil }
        // Only the owner moves a shared note to the trash (ADR-029).
        if item.action == #selector(deleteNote(_:)) {
            guard let id = current else { return false }
            return ((try? store.shareMark(note: id)) ?? nil).map { $0.role == .owner } ?? true
        }
        if item.action == #selector(goBack(_:)) { return history.canGoBack }
        if item.action == #selector(goForward(_:)) { return history.canGoForward }
        if item.action == #selector(putBack(_:)) {
            return current.flatMap { try? store.inTrash(id: $0) } == true
        }
        if item.action == #selector(outlineCommand(_:)) {
            if item.representedObject as? String == "hideDone" { item.state = editor.outlineMode.hidesDone ? .on : .off }
            return outlineShowing
        }
        if item.action == #selector(backToOutline(_:)) {
            return current.flatMap { parentNote(of: $0) } != nil
        }
        return true
    }
}

/// The mode of a note comes from its content (ADR-023): a note with items is an outline.
enum NoteMode {
    /// The top-level note above the item, whose outline shows the item; nil for a top-level
    /// item. `parent` gives the parent of an item, nil for the root.
    static func outlineAncestor(of id: String, parent: (String) -> String?) -> String? {
        var found: String?
        var p = parent(id)
        // A limit, so that a broken tree cannot stop the app.
        for _ in 0..<1_000 {
            guard let q = p, q != rootId() else { return found }
            found = q
            p = parent(q)
        }
        return nil
    }
}

// MARK: Toolbar (F025)

extension NSToolbarItem.Identifier {
    static let listSeparator = NSToolbarItem.Identifier("chaoz.listSeparator")
    static let navigation = NSToolbarItem.Identifier("chaoz.navigation")
    static let format = NSToolbarItem.Identifier("chaoz.format")
    static let info = NSToolbarItem.Identifier("chaoz.info")
}

extension AppDelegate: NSToolbarDelegate {
    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        [.sidebarTrackingSeparator, .listSeparator, .navigation, .flexibleSpace, .format, .info]
    }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar)
    }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier,
                 willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        switch id {
        case .listSeparator:
            // The items after it sit over the editor, right of the note list.
            return NSTrackingSeparatorToolbarItem(identifier: id, splitView: split.splitView, dividerIndex: 1)
        case .navigation:
            let images = ["chevron.left", "chevron.right"].map { NSImage(systemSymbolName: $0, accessibilityDescription: nil)! }
            let group = NSToolbarItemGroup(itemIdentifier: id, images: images, selectionMode: .momentary,
                                           labels: ["Back", "Forward"], target: self, action: #selector(navigate(_:)))
            group.toolTip = "Back and Forward through the visited notes (Control-Command-Arrow)"
            return group
        case .format:
            let item = NSMenuToolbarItem(itemIdentifier: id)
            item.image = NSImage(systemSymbolName: "textformat", accessibilityDescription: "Format")
            item.label = "Format"
            item.toolTip = "Format the text"
            item.showsIndicator = true
            let menu = NSMenu()
            for n in 1...3 { menu.addItem(withTitle: "Heading \(n)", action: #selector(heading(_:)), keyEquivalent: "").tag = n }
            menu.addItem(.separator())
            menu.addItem(withTitle: "Task", action: #selector(task(_:)), keyEquivalent: "")
            menu.addItem(withTitle: "Bulleted List", action: #selector(bulletList(_:)), keyEquivalent: "")
            menu.addItem(withTitle: "Table", action: #selector(table(_:)), keyEquivalent: "")
            menu.addItem(.separator())
            menu.addItem(withTitle: "Bold", action: #selector(bold(_:)), keyEquivalent: "")
            menu.addItem(withTitle: "Italic", action: #selector(italic(_:)), keyEquivalent: "")
            menu.addItem(withTitle: "Code", action: #selector(code(_:)), keyEquivalent: "")
            menu.addItem(withTitle: "Link", action: #selector(link(_:)), keyEquivalent: "")
            // F071: the font of the text.
            menu.addItem(.separator())
            let fonts = NSMenu(title: "Font")
            for f in ReadingFont.allCases {
                fonts.addItem(withTitle: f.title, action: #selector(chooseFont(_:)), keyEquivalent: "").representedObject = f.rawValue
            }
            menu.addItem(withTitle: "Font", action: nil, keyEquivalent: "").submenu = fonts
            item.menu = menu
            return item
        case .info:
            let item = NSToolbarItem(itemIdentifier: id)
            item.image = NSImage(systemSymbolName: "info.circle", accessibilityDescription: "Note Info")
            item.label = "Info"
            item.toolTip = "Counts and dates of the note (Shift-Command-I)"
            item.target = self
            item.action = #selector(showInfo(_:))
            return item
        default:
            return nil
        }
    }
}

/// The visited notes, for Back and Forward. A visit after Back drops the notes ahead of it.
struct NoteHistory {
    private(set) var ids: [String] = []
    private(set) var index = -1
    static let limit = 100

    var canGoBack: Bool { index > 0 }
    var canGoForward: Bool { index + 1 < ids.count }

    mutating func visit(_ id: String) {
        guard index < 0 || ids[index] != id else { return }
        ids.removeSubrange((index + 1)...)
        ids.append(id)
        if ids.count > Self.limit { ids.removeFirst(ids.count - Self.limit) }
        index = ids.count - 1
    }

    /// The previous note that still exists; the index moves to it.
    mutating func back(valid: (String) -> Bool) -> String? {
        var i = index - 1
        while i >= 0 && !valid(ids[i]) { i -= 1 }
        guard i >= 0 else { return nil }
        index = i
        return ids[i]
    }

    mutating func forward(valid: (String) -> Bool) -> String? {
        var i = index + 1
        while i < ids.count && !valid(ids[i]) { i += 1 }
        guard i < ids.count else { return nil }
        index = i
        return ids[i]
    }
}

/// The counts and dates of a note.
final class NoteInfo: NSViewController {
    let text: String, created: Date, changed: Date
    /// With a sign-in: the time of the last sync, and Sync Now (F103).
    var lastSync: (() -> Date?)?
    var syncNow: ((@escaping () -> Void) -> Void)?
    private let synced = NSTextField(labelWithString: "")
    private let syncButton = NSButton(title: "Sync Now", target: nil, action: nil)

    init(text: String, created: Date, changed: Date) {
        self.text = text
        self.created = created
        self.changed = changed
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    static func counts(_ text: String) -> (words: Int, characters: Int, lines: Int) {
        var words = 0
        text.enumerateSubstrings(in: text.startIndex..., options: [.byWords, .substringNotRequired]) { _, _, _, _ in words += 1 }
        let lines = text.isEmpty ? 0 : text.split(separator: "\n", omittingEmptySubsequences: false).count
        return (words, text.count, lines)
    }

    override func loadView() {
        let c = Self.counts(text)
        let dates = DateFormatter()
        dates.dateStyle = .medium
        dates.timeStyle = .short
        let numbers = NumberFormatter()
        numbers.numberStyle = .decimal
        func n(_ v: Int) -> String { numbers.string(from: v as NSNumber) ?? "\(v)" }
        let rows: [(String, String)] = [
            ("Words", n(c.words)), ("Characters", n(c.characters)), ("Lines", n(c.lines)),
            ("Created", dates.string(from: created)), ("Changed", dates.string(from: changed)),
        ]
        let grid = NSGridView(views: rows.map { k, v in
            let key = NSTextField(labelWithString: k)
            key.textColor = Noir.secondaryText
            key.font = .systemFont(ofSize: 12)
            let value = NSTextField(labelWithString: v)
            value.font = .monospacedDigitSystemFont(ofSize: 12, weight: .regular)
            return [key, value]
        })
        grid.column(at: 0).xPlacement = .trailing
        grid.rowSpacing = 6
        grid.columnSpacing = 12
        if syncNow != nil {
            let key = NSTextField(labelWithString: "Synced")
            key.textColor = Noir.secondaryText
            key.font = .systemFont(ofSize: 12)
            synced.font = .monospacedDigitSystemFont(ofSize: 12, weight: .regular)
            grid.addRow(with: [key, synced])
            syncButton.target = self
            syncButton.action = #selector(sync)
            syncButton.controlSize = .small
            grid.addRow(with: [NSGridCell.emptyContentView, syncButton])
            showSynced()
        }
        grid.translatesAutoresizingMaskIntoConstraints = false
        let v = NSView()
        v.addSubview(grid)
        NSLayoutConstraint.activate([
            grid.topAnchor.constraint(equalTo: v.topAnchor, constant: 14),
            grid.bottomAnchor.constraint(equalTo: v.bottomAnchor, constant: -14),
            grid.leadingAnchor.constraint(equalTo: v.leadingAnchor, constant: 16),
            grid.trailingAnchor.constraint(equalTo: v.trailingAnchor, constant: -16),
        ])
        view = v
    }

    private func showSynced() {
        guard let d = lastSync?() else { synced.stringValue = "not yet"; return }
        let f = DateFormatter()
        f.dateStyle = Calendar.current.isDateInToday(d) ? .none : .medium
        f.timeStyle = .medium
        synced.stringValue = f.string(from: d)
    }

    @objc private func sync() {
        syncButton.isEnabled = false
        syncButton.title = "Syncing…"
        syncNow? { [weak self] in
            guard let self else { return }
            self.syncButton.isEnabled = true
            self.syncButton.title = "Sync Now"
            self.showSynced()
        }
    }
}

// MARK: Attachments (F032)

/// The images of the attachments, decoded once.
private let images = NSCache<NSString, NSImage>()

extension AppDelegate {
    /// The image of an attachment, if this Mac has the file and it is an image.
    func attachmentImage(_ hash: String) -> NSImage? {
        if let i = images.object(forKey: hash as NSString) { return i }
        guard let path = store?.attachmentPath(hash: hash), let i = NSImage(contentsOfFile: path) else { return nil }
        images.setObject(i, forKey: hash as NSString)
        return i
    }

    /// A pasted or dropped file becomes an attachment and a Markdown image or link.
    func editor(_ editor: any NoteEditor, attach data: Data, name: String) -> String? {
        guard let a = try? store.putAttachment(data: data) else { return nil }
        let label = name.replacingOccurrences(of: "]", with: "").replacingOccurrences(of: "[", with: "")
        return a.mime.hasPrefix("image/") ? "![\(label)](att:\(a.hash))" : "[\(label)](att:\(a.hash))"
    }

    func attachmentsArrived() {
        editor.refreshImages()
        reloadList(query: list.query)
    }
}

// MARK: History (F034)

extension AppDelegate {
    /// The note of the open note or item.
    var historyNote: String? {
        guard let id = current else { return nil }
        return ((try? store.noteOf(id: id)) ?? nil) ?? id
    }

    private func showFlash(_ text: String) {
        flash = text
        updateStatus()
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
            guard let self, self.flash == text else { return }
            self.flash = nil
            self.updateStatus()
        }
    }

    /// Settings › AI Endpoints (F035). Needs a sign-in.
    @objc func showEndpoints(_ sender: Any?) {
        guard sync.signedIn else {
            let a = NSAlert()
            a.messageText = "Sign in first"
            a.informativeText = "The AI endpoints are on the server. Sign in under Account."
            a.runModal()
            return
        }
        let w = endpointsWindow ?? EndpointsWindow()
        w.run = { [weak self] f, done in self?.sync.call(f, done: done) }
        w.openNote = { [weak self] in self?.historyNote }
        w.title = { [weak self] id in (try? self?.store.get(id: id)).map { NotePreview.title($0.text) } }
        endpointsWindow = w
        w.showWindow(nil)
        w.refresh()
    }

    @objc func shareNote(_ sender: Any?) {
        guard let note = historyNote, let item = try? store.get(id: note) else { return }
        shareWindow?.close()
        let title = item.text.split(separator: "\n", maxSplits: 1).first.map(String.init) ?? "Untitled"
        let w = ShareWindow(title: title.isEmpty ? "Untitled" : title)
        w.reload = { [weak self] done in self?.sync.shareInfo(of: note, done: done) }
        w.share = { [weak self] user, role, done in self?.sync.share(note, with: user, role: role, done: done) }
        w.remove = { [weak self] user, done in self?.sync.unshare(note, user: user, done: done) }
        w.leave = { [weak self] done in
            self?.sync.leave(note) { e in
                if e == nil, self?.current == note { self?.current = nil }
                done(e)
            }
        }
        shareWindow = w
        w.showWindow(nil)
        w.refresh()
    }

    @objc func saveVersion(_ sender: Any?) {
        guard let note = historyNote else { return }
        sync.saveVersion(of: note) { [weak self] r in
            switch r {
            case .success(.some): self?.showFlash("Version saved")
            case .success(.none): self?.showFlash("No change after the last version")
            case .failure(let e): self?.showFlash("Save Version failed: \(e.localizedDescription)")
            }
        }
    }

    @objc func showHistory(_ sender: Any?) { showHistory(select: nil) }

    /// Sync Images: the images of the captures of the inbox note of nyx24 come to this Mac. The
    /// sync does not get them by itself, because they are large and temporary (F127).
    @objc func syncCaptureImages(_ sender: Any?) {
        guard let id = current else { return }
        sync.fetchMissingAttachments(of: id)
        showFlash("The images of the inbox come")
    }

    /// Opens the history, with the version `select` selected if the server has it.
    func showHistory(select: UInt64?) {
        guard let note = historyNote, let item = try? store.get(id: note) else { return }
        saveChanges()
        historyWindow?.close()
        let title = item.text.split(separator: "\n", maxSplits: 1).first.map(String.init) ?? "Untitled"
        let h = HistoryWindow(title: title.isEmpty ? "Untitled" : title, canRestore: (try? store.isReadOnly(id: note)) != true)
        h.load = { [weak self] seq, done in self?.sync.version(of: note, seq: seq, done: done) }
        h.current = { [weak self] in
            self?.flushEdits()
            return (try? self?.store.noteVersion(note: note))??.markdown() ?? ""
        }
        h.restore = { [weak self] v in self?.restoreVersion(v) }
        h.preselect = select
        historyWindow = h
        h.showWindow(nil)
        sync.versions(of: note) { [weak h] r in
            switch r {
            case .success(let list): h?.show(list)
            case .failure(let e): h?.fail("The history needs the server: \(e.localizedDescription)")
            }
        }
    }

    /// A restore is a set of new changes of the note. Undo restores the note as it was before.
    func restoreVersion(_ v: NoteVersion) {
        flushEdits()
        let note = v.note()
        guard let before = try? store.noteVersion(note: note) else { return }
        do {
            try store.restoreNote(version: v)
        } catch {
            NSAlert(error: error).runModal()
            return
        }
        window.undoManager?.registerUndo(withTarget: self) { $0.restoreVersion(before) }
        window.undoManager?.setActionName("Restore Version")
        seenVersion = (try? store.dataVersion()) ?? seenVersion
        if current == note { refreshFromStore() } else { show(note) }
        reloadList(query: list.query)
        sync.changed()
    }
}

// MARK: Ask AI (F036)

extension AppDelegate {
    /// Note › Ask AI: the user types what the agent must do with the note. An agent finds the
    /// request through an MCP endpoint or `chaoz mcp`.
    @objc func askAI(_ sender: Any?) {
        guard let note = historyNote else { return }
        flushEdits()
        let old = (try? store.helpRequest(note: note)) ?? nil
        let a = NSAlert()
        a.messageText = "Ask AI"
        a.informativeText = "Type what an AI agent must do with this note. An agent with access to the note finds the request and answers here."
        let field = NSTextField(string: old.map { $0.state == .open ? $0.text : "" } ?? "")
        field.placeholderString = "Make a clean note of this"
        field.frame = NSRect(x: 0, y: 0, width: 320, height: 24)
        a.accessoryView = field
        a.addButton(withTitle: "Ask")
        a.addButton(withTitle: "Cancel")
        a.window.initialFirstResponder = field
        a.beginSheetModal(for: window) { [weak self] r in
            guard let self, r == .alertFirstButtonReturn else { return }
            let text = field.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { return }
            do {
                try self.store.askHelp(note: note, text: text, askedBy: self.sync.user)
            } catch {
                NSAlert(error: error).runModal()
                return
            }
            self.helpChanged()
        }
    }

    /// Edit › Undo AI Change: the note as it was before the last change of a local agent (F037).
    @objc func undoAIChange(_ sender: Any?) {
        guard let note = historyNote else { return }
        flushEdits()
        do {
            guard try store.undoAgentChange(note: note) else { return showFlash("The note changed after the agent: use History") }
        } catch {
            NSAlert(error: error).runModal()
            return
        }
        seenVersion = (try? store.dataVersion()) ?? seenVersion
        refreshFromStore()
        helpChanged()
    }

    /// Cancel Request or Dismiss in the help bar.
    func endHelpRequest() {
        guard let note = historyNote else { return }
        do {
            try store.cancelHelp(note: note)
        } catch {
            NSAlert(error: error).runModal()
            return
        }
        helpChanged()
    }

    private func helpChanged() {
        seenVersion = (try? store.dataVersion()) ?? seenVersion
        reloadList(query: list.query)
        updateStatus()
        sync.changed()
    }

    func updateHelpBar() {
        guard let store else { return }
        let note = historyNote
        guard let note, ((try? store.requestState(note: note)) ?? nil) != nil else { return helpBar.show(nil) }
        helpBar.show((try? store.helpRequest(note: note)) ?? nil)
    }
}

// MARK: Sync (F031)

extension AppDelegate: SyncHost {
    var syncStore: ChaozStore? { store }

    func flushEdits() {
        saveChanges()
        queue.sync {}
    }

    func syncApplied(changed: [String]) {
        seenVersion = (try? store.dataVersion()) ?? seenVersion
        if changed.isEmpty || changed.contains(where: { $0 == current }) {
            refreshFromStore()
            if let id = current, !outlineShowing {
                editor.isEditable = !((try? store.isReadOnly(id: id)) ?? false)
            }
        } else {
            reloadList(query: list.query)
        }
        updateStatus()
    }

    func syncStatusChanged() { updateStatus() }

    func agentEditing(note: String) {
        guard let id = current, note == (historyNote ?? id) else { return }
        updateStatus()
        // The text goes when no change of the agent comes for a while.
        DispatchQueue.main.asyncAfter(deadline: .now() + SyncController.editingSeconds + 0.5) { [weak self] in self?.updateStatus() }
    }
}

// MARK: The outline of the web client (ADR-042)

extension AppDelegate: WebOutlineDelegate {
    func outlineEdit(_ steps: String) throws -> [String] {
        let ids = try store.outlineEdit(steps: steps)
        scheduleListRefresh()
        return ids
    }

    func outlineRows() -> String? {
        guard outlineShowing else { return nil }
        return current.flatMap { try? store.outlineJson(id: $0) }
    }

    func outlineChanged() {
        updateStatus()
    }

    func outlineModeChanged() {
        updateStatus()
    }

    func outlineFailed(_ message: String) {
        NSLog("chaoz: the store refused a command of the outline: \(message)")
    }

    func outlineOpen(_ id: String) {
        openAsNote(id)
    }
}
