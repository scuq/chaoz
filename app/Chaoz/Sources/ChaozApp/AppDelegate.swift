import AppKit
import ChaozCore
import ChaozEditor

/// The window: the sidebar with filters and tags, the list of notes, and the editor. Each change is saved in
/// the background; there is no save command (principle 2).
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NoteEditorDelegate {
    private var store: ChaozStore!
    /// Saves and index work run here, in order, never on the main thread.
    private let queue = DispatchQueue(label: "chaoz.store")
    private var window: NSWindow!
    fileprivate let editor = TextKit2Editor()
    private let list = NoteList()
    private let sidebar = Sidebar()
    private var current: String?
    private var idle: Timer?
    private var listRefresh: Timer?
    private var seenVersion: UInt64 = 0
    private var appearance: NSKeyValueObservation?
    private var palette: Palette!
    private var settings = AppSettings.load()
    private var settingsWindow: SettingsWindow?
    private var watcher: StoreWatcher?
    /// The editor area: the text of the note, or its outline (F018).
    private let area = NSView(frame: NSRect(x: 0, y: 0, width: 800, height: 760))
    /// Made at the first switch to an outline, then used again for each note.
    private var outliner: Outliner?
    private var readyForInlineOutline = false
    private var modes = NoteModes()
    private var keyObservers: [Any] = []
    /// The outline of the current note shows, not its text.
    var outlineShowing: Bool { visibleOutliner?.inlineNote == false }
    private var visibleOutliner: Outliner? {
        guard let outliner, !outliner.view.isHidden else { return nil }
        return outliner
    }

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
        list.onSearch = { [weak self] query in self?.reloadList(query: query) }
        sidebar.onSelect = { [weak self] _ in
            guard let self else { return }
            self.list.clearSearch()
            self.reloadList(query: "")
        }
        editor.delegate = self
        apply(settings)

        let split = NSSplitViewController()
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
        main.view = area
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
                MainActor.assumeIsolated { self?.updateOutlineKeys() }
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
                self?.outliner?.theme = dark ? .dark : .light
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
                GlobalKeys.shared.onPress = { [weak self] _ in self?.capture(nil) }
                GlobalKeys.shared.register(self.settings.captureKeys)
                self.readyForInlineOutline = true
                if let id = self.current, self.visibleOutliner == nil, self.hasOutline(id) {
                    self.showOutline(inline: true, at: self.editor.selection.location,
                                     length: self.editor.selection.length)
                }
                self.reloadList(query: "")
                self.watcher = StoreWatcher(store: path) { [weak self] in self?.externalChange() }
            }
        }
        if let dir = Measure.snapshotFolder {
            DispatchQueue.main.async { self.snapshots(to: dir) }
        }
    }

    private func apply(_ s: AppSettings) {
        NSApp.appearance = s.appearance
        editor.reading = s.reading
        outliner?.reading = s.reading
    }

    /// Pictures of the screens in both themes, for the review of principle 6.
    private func snapshots(to dir: String) {
        func settle() { RunLoop.current.run(until: Date().addingTimeInterval(0.4)) }
        reloadList(query: "")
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
        reloadList(query: list.query)
        if let outline = visibleOutliner {
            outline.reload()
        } else if let id = current, let item = try? store.get(id: id) {
            let sel = editor.selection
            if hasOutline(id) {
                showOutline(inline: true, at: sel.location, length: sel.length)
            } else if item.text != editor.text {
                editor.open(item.text, at: min(sel.location, (item.text as NSString).length))
            }
        }
    }

    // MARK: Notes

    /// Opens the note, at a match if `length` is not 0, with the match selected.
    private func show(_ id: String, at position: Int = 0, length: Int = 0) {
        guard id != current || length > 0 else { return }
        saveChanges()
        // A match in an item of an outline opens the outline, with the match in the row of the item.
        if length > 0, !modes.isOutline(id),
           let outline = modes.outlineAncestor(of: id, parent: { [store] in (try? store?.get(id: $0))?.parent }) {
            queue.sync {}
            current = outline
            list.select(outline)
            showOutline(focus: id, at: position, length: length)
            return
        }
        // Wait for the saves in the queue, then read the note.
        guard let item = queue.sync(execute: { try? store.get(id: id) }) else { return }
        current = id
        list.select(id)
        if modes.isOutline(id) {
            showOutline(focus: id, at: position, length: length)
            return
        }
        if readyForInlineOutline, hasOutline(id) {
            showOutline(inline: true, at: position, length: length)
            return
        }
        hideOutline()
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

    private func showOutline(inline: Bool = false, focus: String? = nil, at position: Int = 0, length: Int = 0) {
        guard let id = current else { return }
        saveChanges()
        queue.sync {}
        let o: Outliner
        if let existing = visibleOutliner, existing.note.id == id {
            o = existing
        } else {
            guard let model = try? OutlineModel(store: store, note: id) else { return }
            if let outliner {
                o = outliner
                o.open(model)
            } else {
                o = Outliner(model: model, theme: editor.theme, reading: settings.reading)
                o.onChange = { [weak self] in self?.scheduleListRefresh() }
                o.onOpenNote = { [weak self] id in self?.openAsNote(id) }
                o.list.focusOutlineButton.target = self
                o.list.focusOutlineButton.action = #selector(toggleOutline(_:))
                o.view.frame = area.bounds
                o.view.autoresizingMask = [.width, .height]
                area.addSubview(o.view)
                outliner = o
            }
        }
        o.inlineNote = inline
        o.view.isHidden = false
        editor.view.isHidden = true
        o.list.clipChanged()
        if let f = focus, let n = o.model.byId[f] {
            if length > 0 { o.select(n, at: position, length: length) } else { o.navigate(n) }
        } else if inline {
            if length > 0 { o.select(o.note, at: position, length: length) }
            else { o.edit(o.note, at: position) }
        } else {
            o.focus()
        }
        updateOutlineKeys()
    }

    private func hideOutline() {
        outliner?.view.isHidden = true
        editor.view.isHidden = false
        updateOutlineKeys()
    }

    private func updateOutlineKeys() { MainMenu.setOutlineKeys(visibleOutliner != nil && window.isKeyWindow) }

    @objc func toggleOutline(_ sender: Any?) {
        guard let id = current else { return }
        if outlineShowing {
            modes.set(id, outline: false)
            if let outliner = visibleOutliner, !outliner.note.children.isEmpty {
                showOutline(inline: true, at: outliner.currentNode === outliner.note ? outliner.caret ?? 0 : 0)
            } else {
                hideOutline()
                if let item = try? store.get(id: id) { editor.open(item.text, at: 0) }
                editor.focus()
            }
        } else {
            modes.set(id, outline: true)
            let outline = visibleOutliner
            let selected = outline?.currentNode
            showOutline(focus: selected === outline?.note ? nil : selected?.id)
        }
    }

    private func openAsNote(_ id: String) {
        show(id)
    }

    /// The parent of the current note opens as an outline, with the cursor in the note.
    @objc func backToOutline(_ sender: Any?) {
        guard let id = current, let parent = parentNote(of: id) else { return }
        saveChanges()
        modes.set(parent, outline: true)
        current = parent
        list.select(parent)
        showOutline(focus: id)
    }

    private func parentNote(of id: String) -> String? {
        guard let p = (try? store.get(id: id))?.parent, p != rootId() else { return nil }
        return p
    }

    /// The editor of the Format commands: the row with the cursor in the outline.
    private var formatEditor: TextKit2Editor? { visibleOutliner == nil ? editor : visibleOutliner?.focusedEditor }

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
            let hits = (try? store.search(query: query, limit: 100, includeTrash: false)) ?? []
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
                                changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000))
        }
        list.show(rows, selected: current)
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
        listRefresh?.invalidate()
        listRefresh = Timer.scheduledTimer(withTimeInterval: 0.4, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.queue.sync {}
                self.reloadList(query: self.list.query)
                self.seenVersion = (try? self.store.dataVersion()) ?? self.seenVersion
            }
        }
        // Index work when the user is idle (ADR-013).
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
        if current != nil, visibleOutliner == nil, editor.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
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

    @objc func focusEditor() {
        guard let outline = visibleOutliner else { editor.focus(); return }
        if outline.inlineNote { outline.edit(outline.note) } else { outline.focus() }
    }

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

    @objc func bold(_ sender: Any?) { formatEditor?.perform(.bold) }
    @objc func italic(_ sender: Any?) { formatEditor?.perform(.italic) }
    @objc func code(_ sender: Any?) { formatEditor?.perform(.code) }
    @objc func link(_ sender: Any?) { formatEditor?.perform(.link) }
    @objc func heading(_ sender: NSMenuItem) { formatEditor?.perform(.heading(sender.tag)) }
    /// In the outline, Task and Done / Open change the task state of the items (F016).
    @objc func task(_ sender: Any?) {
        if let o = visibleOutliner, !o.inlineNote || o.currentNode !== o.note { o.toggleTask(o.commandNodes) } else { formatEditor?.perform(.task) }
    }
    @objc func toggleDone(_ sender: Any?) {
        if let o = visibleOutliner, !o.inlineNote || o.currentNode !== o.note { o.toggleDone(o.commandNodes) } else { formatEditor?.perform(.toggleDone) }
    }
    @objc func toggleHideMarkdown(_ sender: NSMenuItem) {
        change { $0.hidesMarkdown.toggle() }
    }

    @objc func openSettings(_ sender: Any?) {
        if settingsWindow == nil {
            let w = SettingsWindow(settings: settings)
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

    @objc func bigger(_ sender: Any?) { change { $0.fontSize = min(28, $0.fontSize + 1) } }
    @objc func smaller(_ sender: Any?) { change { $0.fontSize = max(11, $0.fontSize - 1) } }
}

extension AppDelegate: NSMenuItemValidation {
    /// The check mark of the switches in the menus.
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if item.action == #selector(toggleHideMarkdown(_:)) {
            item.state = editor.reading.hidesMarkdown ? .on : .off
        }
        if item.action == #selector(toggleOutline(_:)) {
            item.state = outlineShowing ? .on : .off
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
        if item.action == #selector(putBack(_:)) {
            return current.flatMap { try? store.inTrash(id: $0) } == true
        }
        if item.action == #selector(backToOutline(_:)) {
            return current.flatMap { parentNote(of: $0) } != nil
        }
        return true
    }
}

/// The mode of each note, text or outline (F018), kept in the user defaults.
struct NoteModes {
    let defaults: UserDefaults
    private static let key = "outlineNotes"
    private var outline: Set<String>

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        outline = Set(defaults.stringArray(forKey: Self.key) ?? [])
    }

    func isOutline(_ id: String) -> Bool { outline.contains(id) }

    /// The nearest note above the item that shows as an outline; nil if there is none.
    /// `parent` gives the parent of an item, nil for the root.
    func outlineAncestor(of id: String, parent: (String) -> String?) -> String? {
        var p = parent(id)
        // A limit, so that a broken tree cannot stop the app.
        for _ in 0..<1_000 {
            guard let q = p, q != rootId() else { return nil }
            if outline.contains(q) { return q }
            p = parent(q)
        }
        return nil
    }

    mutating func set(_ id: String, outline on: Bool) {
        if on { outline.insert(id) } else { outline.remove(id) }
        defaults.set(Array(outline).sorted(), forKey: Self.key)
    }
}
