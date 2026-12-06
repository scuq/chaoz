import AppKit

/// The menus. They give the standard keys: Command-C, Command-V, Command-Z, and so on.
enum MainMenu {
    @MainActor
    static func make() -> NSMenu {
        let main = NSMenu()

        let appMenu = NSMenu(title: "chaoz")
        appMenu.addItem(withTitle: "About chaoz", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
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
        format.addItem(withTitle: "Bulleted List", action: #selector(AppDelegate.bulletList(_:)), keyEquivalent: "8")
            .keyEquivalentModifierMask = [.command, .shift]
        format.addItem(withTitle: "Table", action: #selector(AppDelegate.table(_:)), keyEquivalent: "")
        add(format, to: main)

        let view = NSMenu(title: "View")
        view.addItem(withTitle: "Show or Hide the Sidebar", action: #selector(NSSplitViewController.toggleSidebar(_:)), keyEquivalent: "s")
            .keyEquivalentModifierMask = [.command, .control]
        view.addItem(withTitle: "Hide Markdown Characters", action: #selector(AppDelegate.toggleHideMarkdown(_:)), keyEquivalent: "h")
            .keyEquivalentModifierMask = [.command, .shift]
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

        // F012: the tree commands. Only the outline mode has these actions (OutlineView). A menu
        // item that is off still takes its key, so the items have their keys only while the outline
        // shows in the key window (setOutlineKeys); in the text of a note the keys stay with the editor.
        let outline = NSMenu(title: "Outline")
        func key(_ title: String, _ action: Selector, _ k: String, _ mods: NSEvent.ModifierFlags) {
            outline.addItem(withTitle: title, action: action, keyEquivalent: "").representedObject = OutlineKey(key: k, modifiers: mods)
        }
        let up = String(UnicodeScalar(NSUpArrowFunctionKey)!), down = String(UnicodeScalar(NSDownArrowFunctionKey)!)
        // The add keys are Return keys of the command mode (ADR-020), not menu keys: while the
        // user types, Return belongs to the text.
        outline.addItem(withTitle: "Add Group", action: #selector(OutlineView.addGroup(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Add Item Below (Return)", action: #selector(OutlineView.addItemBelow(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Add Item Above (Option-Return)", action: #selector(OutlineView.addItemAbove(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Add Child (Shift-Return)", action: #selector(OutlineView.addChild(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Edit Item (F2, e e)", action: #selector(OutlineView.editItem(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Delete Item (Delete)", action: #selector(OutlineView.deleteItems(_:)), keyEquivalent: "")
        outline.addItem(.separator())
        // F016: Format › Task (Command-Shift-T) makes the item a task, Format › Done / Open toggles it.
        outline.addItem(withTitle: "Done or Open (Space)", action: #selector(OutlineView.toggleDoneItems(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Hide Done Items", action: #selector(OutlineView.toggleHideDone(_:)), keyEquivalent: "")
        outline.addItem(.separator())
        // F014: the branch in focus.
        outline.addItem(withTitle: "Focus on the Branch (Shift-Right, f f)", action: #selector(OutlineView.focusBranch(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Focus on the Parent (Shift-Left, f u)", action: #selector(OutlineView.focusParent(_:)), keyEquivalent: "")
        outline.addItem(.separator())
        outline.addItem(withTitle: "Indent (Tab)", action: #selector(OutlineView.indentItems(_:)), keyEquivalent: "")
        outline.addItem(withTitle: "Outdent (Shift-Tab)", action: #selector(OutlineView.outdentItems(_:)), keyEquivalent: "")
        outline.addItem(.separator())
        key("Move Up", #selector(OutlineView.moveItemUp(_:)), up, [.command, .shift])
        key("Move Down", #selector(OutlineView.moveItemDown(_:)), down, [.command, .shift])
        key("Move to the Top of the Level", #selector(OutlineView.moveItemToTop(_:)), up, [.command, .shift, .option])
        key("Move to the End of the Level", #selector(OutlineView.moveItemToEnd(_:)), down, [.command, .shift, .option])
        outline.addItem(.separator())
        key("Duplicate", #selector(OutlineView.duplicateItems(_:)), "d", [.command])
        key("Open as Note", #selector(OutlineView.openAsNote(_:)), "o", [.command])
        outline.addItem(withTitle: "Lines to Items", action: #selector(OutlineView.linesToItems(_:)), keyEquivalent: "")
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
        add(note, to: main)

        let window = NSMenu(title: "Window")
        window.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        add(window, to: main)
        NSApplication.shared.windowsMenu = window
        return main
    }

    @MainActor
    /// Gives the items of the Outline menu their keys, or takes the keys away.
    static func setOutlineKeys(_ on: Bool, in main: NSMenu? = NSApp.mainMenu) {
        for item in main?.item(withTitle: "Outline")?.submenu?.items ?? [] {
            guard let k = item.representedObject as? OutlineKey else { continue }
            item.keyEquivalent = on ? k.key : ""
            item.keyEquivalentModifierMask = on ? k.modifiers : []
        }
    }

    private static func add(_ menu: NSMenu, to main: NSMenu) {
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        main.addItem(item)
    }
}

/// The key of an item of the Outline menu while the outline shows in the key window.
final class OutlineKey: NSObject {
    let key: String
    let modifiers: NSEvent.ModifierFlags
    init(key: String, modifiers: NSEvent.ModifierFlags) {
        self.key = key
        self.modifiers = modifiers
    }
}
