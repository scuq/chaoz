import AppKit

/// The menus. They give the standard keys: Command-C, Command-V, Command-Z, and so on.
enum MainMenu {
    @MainActor
    static func make() -> NSMenu {
        let main = NSMenu()

        let appMenu = NSMenu(title: "chaoz")
        appMenu.addItem(withTitle: "About chaoz", action: #selector(AppDelegate.showAbout(_:)), keyEquivalent: "")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Settings…", action: #selector(AppDelegate.openSettings(_:)), keyEquivalent: ",")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide chaoz", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(withTitle: "Quit chaoz", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        add(appMenu, to: main)

        let file = NSMenu(title: "File")
        file.addItem(withTitle: "New Note", action: #selector(AppDelegate.newNote(_:)), keyEquivalent: "n")
        // The global keys of quick capture are in the settings, not in the menu (F010).
        file.addItem(withTitle: "Quick Capture", action: #selector(AppDelegate.capture(_:)), keyEquivalent: "")
        file.addItem(withTitle: "Open Palette", action: #selector(AppDelegate.openPalette(_:)), keyEquivalent: "k")
        file.addItem(withTitle: "Search in Sidebar", action: #selector(AppDelegate.findNotes(_:)), keyEquivalent: "f")
            .keyEquivalentModifierMask = [.command, .shift]
        let delete = file.addItem(withTitle: "Move Note to Trash", action: #selector(AppDelegate.deleteNote(_:)), keyEquivalent: "\u{8}")
        delete.keyEquivalentModifierMask = [.command]
        file.addItem(withTitle: "Put Back", action: #selector(AppDelegate.putBack(_:)), keyEquivalent: "")
        file.addItem(.separator())
        file.addItem(withTitle: "Pin Note", action: #selector(AppDelegate.togglePinned(_:)), keyEquivalent: "p")
            .keyEquivalentModifierMask = [.command, .control]
        file.addItem(withTitle: "Archive Note", action: #selector(AppDelegate.toggleArchived(_:)), keyEquivalent: "a")
            .keyEquivalentModifierMask = [.command, .control]
        file.addItem(.separator())
        // F017: the note with its outline, for other apps.
        file.addItem(withTitle: "Export as Markdown…", action: #selector(AppDelegate.exportMarkdown(_:)), keyEquivalent: "")
        file.addItem(withTitle: "Export as OPML…", action: #selector(AppDelegate.exportOPML(_:)), keyEquivalent: "")
        file.addItem(withTitle: "Export as PDF…", action: #selector(AppDelegate.exportPDF(_:)), keyEquivalent: "")
        file.addItem(withTitle: "Back Up All Notes…", action: #selector(AppDelegate.backUpAllNotes(_:)), keyEquivalent: "")
        file.addItem(.separator())
        // F103: get the changes of the server at once, for example the changes of an agent.
        file.addItem(withTitle: "Sync Now", action: #selector(AppDelegate.syncNow(_:)), keyEquivalent: "r")
            .keyEquivalentModifierMask = [.command, .control]
        file.addItem(.separator())
        file.addItem(withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        add(file, to: main)

        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        let redo = edit.addItem(withTitle: "Redo", action: Selector(("redo:")), keyEquivalent: "z")
        redo.keyEquivalentModifierMask = [.command, .shift]
        // F037: the change of a local agent, also after a restart.
        edit.addItem(withTitle: "Undo AI Change", action: #selector(AppDelegate.undoAIChange(_:)), keyEquivalent: "")
        edit.addItem(.separator())
        edit.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        edit.addItem(.separator())
        let find = edit.addItem(withTitle: "Find in Note", action: #selector(NSTextView.performFindPanelAction(_:)), keyEquivalent: "f")
        find.tag = Int(NSFindPanelAction.showFindPanel.rawValue)
        add(edit, to: main)

        let format = NSMenu(title: "Format")
        format.addItem(withTitle: "Bold", action: #selector(AppDelegate.bold(_:)), keyEquivalent: "b")
        format.addItem(withTitle: "Italic", action: #selector(AppDelegate.italic(_:)), keyEquivalent: "i")
        format.addItem(withTitle: "Code", action: #selector(AppDelegate.code(_:)), keyEquivalent: "e")
        format.addItem(withTitle: "Link", action: #selector(AppDelegate.link(_:)), keyEquivalent: "l")
        format.addItem(.separator())
        for n in 1...3 {
            format.addItem(withTitle: "Heading \(n)", action: #selector(AppDelegate.heading(_:)), keyEquivalent: "\(n)").tag = n
        }
        format.addItem(.separator())
        let task = format.addItem(withTitle: "Task", action: #selector(AppDelegate.task(_:)), keyEquivalent: "t")
        task.keyEquivalentModifierMask = [.command, .shift]
        format.addItem(withTitle: "Done / Open", action: #selector(AppDelegate.toggleDone(_:)), keyEquivalent: "\r")
        // F091: the task is done, with a note and the date that hide unless View › Show Done Notes.
        format.addItem(withTitle: "Done with Note", action: #selector(AppDelegate.doneNote(_:)), keyEquivalent: "\r")
            .keyEquivalentModifierMask = [.command, .shift]
        format.addItem(withTitle: "Bulleted List", action: #selector(AppDelegate.bulletList(_:)), keyEquivalent: "8")
            .keyEquivalentModifierMask = [.command, .shift]
        format.addItem(withTitle: "Table", action: #selector(AppDelegate.table(_:)), keyEquivalent: "")
        add(format, to: main)

        let view = NSMenu(title: "View")
        view.addItem(withTitle: "Show or Hide the Sidebar", action: #selector(NSSplitViewController.toggleSidebar(_:)), keyEquivalent: "s")
            .keyEquivalentModifierMask = [.command, .control]
        view.addItem(withTitle: "Hide Markdown Characters", action: #selector(AppDelegate.toggleHideMarkdown(_:)), keyEquivalent: "h")
            .keyEquivalentModifierMask = [.command, .shift]
        view.addItem(withTitle: "Show Done Notes", action: #selector(AppDelegate.toggleDoneNotes(_:)), keyEquivalent: "j")
            .keyEquivalentModifierMask = [.command, .shift]
        view.addItem(withTitle: "Show Format Bar", action: #selector(AppDelegate.toggleFormatBar(_:)), keyEquivalent: "")
        // ADR-023: the note converts between text and outline; back from an item to the outline of its parent.
        view.addItem(withTitle: "Convert to Outline", action: #selector(AppDelegate.toggleOutline(_:)), keyEquivalent: "o")
            .keyEquivalentModifierMask = [.command, .shift]
        view.addItem(withTitle: "Back to the Outline", action: #selector(AppDelegate.backToOutline(_:)), keyEquivalent: "[")
        view.addItem(.separator())
        let left = String(UnicodeScalar(NSLeftArrowFunctionKey)!), right = String(UnicodeScalar(NSRightArrowFunctionKey)!)
        view.addItem(withTitle: "Back", action: #selector(AppDelegate.goBack(_:)), keyEquivalent: left)
            .keyEquivalentModifierMask = [.command, .control]
        view.addItem(withTitle: "Forward", action: #selector(AppDelegate.goForward(_:)), keyEquivalent: right)
            .keyEquivalentModifierMask = [.command, .control]
        view.addItem(withTitle: "Note Info", action: #selector(AppDelegate.showInfo(_:)), keyEquivalent: "i")
            .keyEquivalentModifierMask = [.command, .shift]
        view.addItem(.separator())
        view.addItem(withTitle: "Bigger Text", action: #selector(AppDelegate.bigger(_:)), keyEquivalent: "+")
        view.addItem(withTitle: "Smaller Text", action: #selector(AppDelegate.smaller(_:)), keyEquivalent: "-")
        add(view, to: main)

        // F012: the tree commands of the outline (ADR-042). The outline in the web view takes its
        // own keys; the titles name them. Each item runs the command of web/app/src/lib/outlinekeys.js.
        let outline = NSMenu(title: "Outline")
        func command(_ title: String, _ name: String) {
            outline.addItem(withTitle: title, action: #selector(AppDelegate.outlineCommand(_:)), keyEquivalent: "").representedObject = name
        }
        command("Add Item Below (Return)", "addBelow")
        command("Add Item Above (Option-Return)", "addAbove")
        command("Add Child (Shift-Return)", "addChild")
        command("Edit Item (F2, e e)", "editEnd")
        command("Delete Item (Delete, d d)", "trash")
        outline.addItem(.separator())
        // F016: Format › Task (Command-Shift-T) makes the item a task, Format › Done / Open toggles it.
        command("Done or Open (Space)", "done")
        command("Hide Done Items (z d)", "hideDone")
        // F074: a checklist is an outline with the tag #list; its done items show last.
        command("Make Checklist or Outline", "checklist")
        command("Uncheck All Items", "uncheckAll")
        outline.addItem(.separator())
        // F014: the branch in focus, and the depth.
        command("Focus on the Branch (Shift-Right, f f)", "focusBranch")
        command("Focus on the Parent (Shift-Left, f u)", "focusParent")
        command("Collapse All (1)", "collapseAll")
        command("Expand All (0)", "expandAll")
        outline.addItem(.separator())
        command("Indent (Tab)", "indent")
        command("Outdent (Shift-Tab)", "outdent")
        outline.addItem(.separator())
        command("Move Up (Shift-Command-Up)", "moveUp")
        command("Move Down (Shift-Command-Down)", "moveDown")
        command("Move to the Top of the Level (m t)", "moveToTop")
        command("Move to the End of the Level (m b)", "moveToEnd")
        outline.addItem(.separator())
        command("Duplicate (Command-D)", "duplicate")
        command("Copy as Markdown (y y)", "copy")
        command("Paste Lines as Items (p)", "paste")
        command("Open as Note (g o)", "openAsNote")
        add(outline, to: main)

        // F034: the versions of a note on the server.
        let note = NSMenu(title: "Note")
        // F033: the members of a note.
        note.addItem(withTitle: "Share…", action: #selector(AppDelegate.shareNote(_:)), keyEquivalent: "")
        // F036: a help request for an AI agent.
        note.addItem(withTitle: "Ask AI…", action: #selector(AppDelegate.askAI(_:)), keyEquivalent: "a")
            .keyEquivalentModifierMask = [.command, .option]
        note.addItem(.separator())
        note.addItem(withTitle: "Save Version", action: #selector(AppDelegate.saveVersion(_:)), keyEquivalent: "")
        note.addItem(withTitle: "History…", action: #selector(AppDelegate.showHistory(_:)), keyEquivalent: "")
        // F127: the images of the inbox of nyx24 come only on request.
        note.addItem(withTitle: "Sync Images", action: #selector(AppDelegate.syncCaptureImages(_:)), keyEquivalent: "")
        add(note, to: main)

        let window = NSMenu(title: "Window")
        window.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        add(window, to: main)
        NSApplication.shared.windowsMenu = window
        return main
    }

    private static func add(_ menu: NSMenu, to main: NSMenu) {
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        main.addItem(item)
    }
}
