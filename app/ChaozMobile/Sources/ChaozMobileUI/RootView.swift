import ChaozCore
import ChaozEditor
import ChaozShared
import SwiftUI

/// The window of the app (F112, ADR-048): the sidebar, the note list with the search, and the
/// note. Three columns on the iPad; on the iPhone the columns collapse to a stack.
public struct RootView: View {
    @Bindable var model: NotesModel
    @Environment(\.colorScheme) private var scheme
    @Environment(\.scenePhase) private var phase
    @Environment(\.horizontalSizeClass) private var size
    @State private var columns = NavigationSplitViewVisibility.all
    /// The row of the sidebar. On the iPhone it is empty while the sidebar shows, so that a tap
    /// on the same entry opens it again.
    @State private var pick: SidebarEntry?
    /// The column that the iPhone shows: a new note from a capture shows the editor (F114).
    @State private var compactColumn = NavigationSplitViewColumn.content
    @FocusState private var searching: Bool

    public init(model: NotesModel) { self.model = model }

    public var body: some View {
        NavigationSplitView(columnVisibility: $columns, preferredCompactColumn: $compactColumn) {
            SidebarView(model: model, pick: $pick)
        } content: {
            NoteListView(model: model, searching: $searching)
        } detail: {
            NoteView(model: model)
        }
        .tint(Noir.bloodRed)
        .onAppear { model.editor.theme = scheme == .dark ? .dark : .light }
        .onChange(of: scheme) { _, s in model.editor.theme = s == .dark ? .dark : .light }
        .onChange(of: phase) { _, p in
            switch p {
            case .background:
                model.flush()
                model.sync.suspend()
                BackgroundSync.schedule()
            case .active:
                model.externalChange()
                model.sync.resume()
            default:
                break
            }
        }
        .background { KeyCommands(model: model, searching: $searching) }
        .onAppear { model.takeCaptureRequest() }
        .onChange(of: model.selection) { _, id in if id != nil { compactColumn = .detail } }
        .onAppear { pick = model.filter }
        .onChange(of: pick) { _, p in
            guard let p else { return }
            model.filter = p
            compactColumn = .content
        }
        .onChange(of: model.filter) { _, f in if size != .compact { pick = f } }
        // Back on the iPhone: the row that was open is no more selected, so a second tap on it
        // opens it again. A List does not report a tap on the row that is selected.
        .onChange(of: compactColumn) { _, c in
            guard size == .compact else { return }
            if c == .sidebar { pick = nil }
            if c != .detail { model.selection = nil }
        }
        .onReceive(NotificationCenter.default.publisher(for: CaptureRequests.newNote)) { _ in model.takeCaptureRequest() }
        #if DEBUG
        // After the first layout: on the iPhone the split view sets its column at the start.
        .task {
            try? await Task.sleep(for: .seconds(1))
            if let c = model.screenshotScene() {
                compactColumn = c
                if c == .sidebar { columns = .all }
            }
        }
        #endif
    }
}

/// The fixed filters and the tags (F024).
struct SidebarView: View {
    @Bindable var model: NotesModel
    @Binding var pick: SidebarEntry?
    @State private var account = false

    var body: some View {
        List(selection: $pick) {
            if model.sidebarQuery.trimmingCharacters(in: .whitespaces).isEmpty {
                Section {
                    ForEach(NotesModel.fixedEntries, id: \.self) { e in
                        Label(e.title, systemImage: e.symbol).tag(e)
                    }
                }
                if !model.tags.isEmpty {
                    Section("Tags") {
                        OutlineGroup(model.tags, children: \.children) { t in
                            Label(t.title, systemImage: "number").tag(SidebarEntry.tag(t.id))
                        }
                    }
                }
            } else {
                // The search of all notes, with no step into All Notes first.
                Section {
                    ForEach(model.matches) { row in
                        Button { model.openMatch(row.id) } label: { NoteRow(row: row) }
                            .buttonStyle(.plain)
                    }
                }
            }
        }
        .searchable(text: $model.sidebarQuery, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search all notes")
        .overlay {
            if !model.sidebarQuery.trimmingCharacters(in: .whitespaces).isEmpty && model.matches.isEmpty {
                ContentUnavailableView.search(text: model.sidebarQuery)
            }
        }
        .scrollContentBackground(.hidden)
        .background(Noir.sidebar)
        .navigationTitle("chaoz")
        .refreshable { await model.sync.refresh() }
        .safeAreaInset(edge: .bottom) {
            if !model.syncStatus.isEmpty {
                Text(model.syncStatus)
                    .font(Fonts.plex(12, relativeTo: .caption))
                    .foregroundStyle(Noir.bloodRed)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal)
                    .padding(.vertical, 6)
                    .background(Noir.sidebar)
            }
        }
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button { account = true } label: {
                    Label("Sync", systemImage: model.signedIn ? "arrow.triangle.2.circlepath.icloud" : "icloud.slash")
                }
            }
        }
        .sheet(isPresented: $account) { AccountView(model: model) }
    }
}

/// The notes of the filter, or the matches of the search (F023).
struct NoteListView: View {
    @Bindable var model: NotesModel
    var searching: FocusState<Bool>.Binding

    var body: some View {
        List(model.rows, selection: $model.selection) { row in
            NoteRow(row: row)
                .tag(row.id)
                .swipeActions {
                    Button(role: .destructive) { model.trashNote(row.id) } label: { Label("Move to Trash", systemImage: "trash") }
                    ArchiveButton(model: model, id: row.id)
                }
        }
        .scrollContentBackground(.hidden)
        .background(Noir.background)
        .searchable(text: $model.query, prompt: "Search notes")
        .searchFocused(searching)
        .overlay {
            if model.rows.isEmpty {
                ContentUnavailableView(model.query.isEmpty ? "No notes" : "No match", systemImage: "note.text")
            }
        }
        .navigationTitle(model.filter.title)
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button { model.newNote() } label: { Label("New Note", systemImage: "square.and.pencil") }
            }
        }
    }
}

/// A note in a list: the title, the start of the text or the match, and the time of the change.
struct NoteRow: View {
    let row: NotesModel.Row

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(row.title)
                .font(Fonts.plex(17, relativeTo: .headline).weight(.semibold))
                .foregroundStyle(Noir.text)
                .lineLimit(1)
            if !row.detail.isEmpty {
                Text(row.detail)
                    .font(Fonts.plex(15, relativeTo: .subheadline))
                    .foregroundStyle(Noir.secondaryText)
                    .lineLimit(2)
            }
            Text(row.changed, format: .relative(presentation: .named))
                .font(Fonts.plex(12, relativeTo: .caption))
                .foregroundStyle(Noir.secondaryText)
        }
        .padding(.vertical, 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}

/// The open note in the editor, or a hint with no note.
struct NoteView: View {
    @Bindable var model: NotesModel

    var body: some View {
        ZStack {
            Noir.background.ignoresSafeArea()
            EditorHost(editor: model.editor)
                .opacity(model.selection == nil ? 0 : 1)
            if model.selection == nil {
                ContentUnavailableView("No note open", systemImage: "note.text", description: Text("Pick a note, or make a new one."))
            }
        }
        .toolbar {
            if model.selection != nil {
                ToolbarItem(placement: .secondaryAction) {
                    Button { model.toggleOutline() } label: {
                        Label(model.showsOutline ? "Convert to Text" : "Convert to Outline", systemImage: "list.bullet.indent")
                    }
                    .disabled(model.readOnly)
                }
                ToolbarItem(placement: .secondaryAction) {
                    ArchiveButton(model: model, id: nil)
                }
                ToolbarItem(placement: .secondaryAction) {
                    Button(role: .destructive) { model.trashNote() } label: { Label("Move to Trash", systemImage: "trash") }
                }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }
}

/// Archive, or Move Out of the Archive for a note in the archive (F119): a row if `id` is set,
/// else the open note.
struct ArchiveButton: View {
    @Bindable var model: NotesModel
    let id: String?

    var body: some View {
        let archived = model.isArchived(id)
        Button { model.toggleArchived(id) } label: {
            Label(archived ? "Move Out of the Archive" : "Archive", systemImage: archived ? "tray.and.arrow.up" : "archivebox")
        }
    }
}
