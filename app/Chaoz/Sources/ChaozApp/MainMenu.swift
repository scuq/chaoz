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
        file.addItem(.separator())
        file.addItem(withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        add(file, to: main)

        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        let redo = edit.addItem(withTitle: "Redo", action: Selector(("redo:")), keyEquivalent: "z")
        redo.keyEquivalentModifierMask = [.command, .shift]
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
        add(format, to: main)

        let view = NSMenu(title: "View")
        view.addItem(withTitle: "Show or Hide the Sidebar", action: #selector(NSSplitViewController.toggleSidebar(_:)), keyEquivalent: "s")
            .keyEquivalentModifierMask = [.command, .control]
        view.addItem(withTitle: "Hide Markdown Characters", action: #selector(AppDelegate.toggleHideMarkdown(_:)), keyEquivalent: "h")
            .keyEquivalentModifierMask = [.command, .shift]
        view.addItem(withTitle: "Bigger Text", action: #selector(AppDelegate.bigger(_:)), keyEquivalent: "+")
        view.addItem(withTitle: "Smaller Text", action: #selector(AppDelegate.smaller(_:)), keyEquivalent: "-")
        add(view, to: main)

        let window = NSMenu(title: "Window")
        window.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        window.addItem(.separator())
        // F011: the spike of the outliner, on its own store of 10,000 items.
        window.addItem(withTitle: "Outliner Spike", action: #selector(AppDelegate.openOutlinerSpike(_:)), keyEquivalent: "")
        add(window, to: main)
        NSApplication.shared.windowsMenu = window
        return main
    }

    @MainActor
    private static func add(_ menu: NSMenu, to main: NSMenu) {
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        main.addItem(item)
    }
}
