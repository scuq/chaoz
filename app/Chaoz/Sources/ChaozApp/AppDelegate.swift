import AppKit
import ChaozCore
import ChaozEditor

/// The window: the list of notes on the left, the editor on the right. Each change is saved in
/// the background; there is no save command (principle 2).
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NoteEditorDelegate {
    private var store: ChaozStore!
    /// Saves and index work run here, in order, never on the main thread.
    private let queue = DispatchQueue(label: "chaoz.store")
    private var window: NSWindow!
    fileprivate let editor = TextKit2Editor()
    private let list = NoteList()
    private var current: String?
    private var idle: Timer?
    private var listRefresh: Timer?
    private var seenVersion: UInt64 = 0
    private var appearance: NSKeyValueObservation?
    private var palette: Palette!
    private var settings = AppSettings.load()
    private var settingsWindow: SettingsWindow?
    private var watcher: StoreWatcher?
    private var outliner: OutlineController?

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
        editor.delegate = self
        apply(settings)

        let split = NSSplitViewController()
        let side = NSSplitViewItem(sidebarWithViewController: list)
        side.minimumThickness = 220
        side.maximumThickness = 420
        let main = NSViewController()
        main.view = editor.view
        let content = NSSplitViewItem(viewController: main)
        content.minimumThickness = 360
        split.addSplitViewItem(side)
        split.addSplitViewItem(content)

        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1100, height: 760),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                          backing: .buffered, defer: false)
        window.title = "chaoz"
        // Closing the window hides it: the app keeps running for the global keys (F010).
        window.isReleasedWhenClosed = false
        window.backgroundColor = Noir.background
        window.titlebarAppearsTransparent = true
        // The content view controller sets the window to the size of its view. So the view gets
        // its size first, and the window lays out once. A saved frame below the minimum does not count.
        split.view.setFrameSize(NSSize(width: 1100, height: 760))
        window.contentViewController = split
        let minimum = NSSize(width: 700, height: 450)
        window.contentMinSize = minimum
        window.center()
        if window.setFrameUsingName("chaoz.main"),
           window.frame.width < minimum.width || window.frame.height < minimum.height {
            window.setContentSize(NSSize(width: 1100, height: 760))
            window.center()
        }
        window.setFrameAutosaveName("chaoz.main")
        window.makeKeyAndOrderFront(nil)

        palette = Palette(model: PaletteModel(menu: NSApp.mainMenu ?? NSMenu()) { [weak self] q in
            self?.paletteNotes(q) ?? []
        })
        palette.onOpenNote = { [weak self] n in self?.show(n.id, at: n.position, length: n.length) }

        appearance = NSApp.observe(\.effectiveAppearance, options: [.initial]) { [weak self] app, _ in
            let dark = app.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            MainActor.assumeIsolated { self?.editor.theme = dark ? .dark : .light }
        }
        seenVersion = (try? store.dataVersion()) ?? 0
        // Only the newest note before the user can type; the list follows after the first display.
        if let first = (try? store.recent(limit: 1))?.first { show(first) } else { newNote(nil) }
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
        if let id = current, let item = try? store.get(id: id), item.text != editor.text {
            let sel = editor.selection
            editor.open(item.text, at: min(sel.location, (item.text as NSString).length))
        }
    }

    // MARK: Notes

    /// Opens the note, at a match if `length` is not 0, with the match selected.
    private func show(_ id: String, at position: Int = 0, length: Int = 0) {
        guard id != current || length > 0 else { return }
        saveChanges()
        // Wait for the saves in the queue, then read the note.
        guard let item = queue.sync(execute: { try? store.get(id: id) }) else { return }
        current = id
        editor.open(item.text, at: position)
        if length > 0 { editor.selection = EditorSelection(location: position, length: length) }
        list.select(id)
        editor.focus()
    }

    /// The notes of the palette: the newest for an empty query, else the core search.
    private func paletteNotes(_ query: String) -> [PaletteModel.Note] {
        if query.trimmingCharacters(in: .whitespaces).isEmpty {
            let ids = (try? store.recent(limit: 20)) ?? []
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
        if q.isEmpty {
            ids = (try? store.recent(limit: 500)) ?? []
        } else {
            let hits = (try? store.search(query: query, limit: 100, includeTrash: false)) ?? []
            ids = hits.map(\.item)
            for h in hits { snippets[h.item] = h.snippet }
        }
        let rows: [NoteList.Row] = ids.compactMap { id in
            guard let item = try? store.get(id: id) else { return nil }
            return NoteList.Row(id: id, title: Self.title(item.text), detail: snippets[id] ?? Self.second(item.text),
                                changed: Date(timeIntervalSince1970: Double(item.changedMs) / 1000))
        }
        list.show(rows, selected: current)
    }

    private static func lines(_ text: String) -> [Substring] {
        text.split(separator: "\n", omittingEmptySubsequences: true)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
            .map { Substring($0) }
    }

    static func title(_ text: String) -> String {
        guard let l = lines(text).first else { return "New note" }
        let t = l.drop { $0 == "#" }.trimmingCharacters(in: .whitespaces)
        return t.isEmpty ? "New note" : String(t.prefix(80))
    }

    static func second(_ text: String) -> String {
        lines(text).dropFirst().first.map { String($0.prefix(120)) } ?? ""
    }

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
        if current != nil, editor.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            editor.focus()
        } else {
            newNote(nil)
        }
    }

    @objc func findNotes(_ sender: Any?) { list.focusSearch() }

    /// F011: the outliner spike on its own store, outline-spike.db next to the store, or
    /// CHAOZ_OUTLINE_STORE. The first open makes 10,000 items, which takes some seconds.
    @objc func openOutlinerSpike(_ sender: Any?) {
        if let o = outliner { o.window.makeKeyAndOrderFront(nil); return }
        let path = ProcessInfo.processInfo.environment["CHAOZ_OUTLINE_STORE"]
            ?? StoreLocation.defaultStore().deletingLastPathComponent().appendingPathComponent("outline-spike.db").path
        do {
            let s = try ChaozStore.open(path: path)
            if try s.children(parent: rootId()).isEmpty { try OutlineModel.generate(in: s) }
            let o = OutlineController(model: try OutlineModel(store: s), settings: settings)
            outliner = o
            o.show()
        } catch {
            NSAlert(error: error).runModal()
        }
    }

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

    @objc func bold(_ sender: Any?) { editor.perform(.bold) }
    @objc func italic(_ sender: Any?) { editor.perform(.italic) }
    @objc func code(_ sender: Any?) { editor.perform(.code) }
    @objc func link(_ sender: Any?) { editor.perform(.link) }
    @objc func heading(_ sender: NSMenuItem) { editor.perform(.heading(sender.tag)) }
    @objc func task(_ sender: Any?) { editor.perform(.task) }
    @objc func toggleDone(_ sender: Any?) { editor.perform(.toggleDone) }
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
        return true
    }
}
