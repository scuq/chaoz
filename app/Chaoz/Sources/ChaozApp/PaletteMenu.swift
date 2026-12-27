import AppKit
import ChaozShared

/// The commands of the palette of the Mac app: the items of its menus (ChaozShared/PaletteModel).
@MainActor
public extension PaletteModel {
    convenience init(menu: NSMenu, searchNotes: @escaping (String) -> [Note]) {
        self.init(commands: Self.commands(in: menu), searchNotes: searchNotes)
    }

    /// Each item of the menus that does something, except the item that opens the palette.
    static func commands(in menu: NSMenu, path: String = "") -> [PaletteCommand] {
        var out: [PaletteCommand] = []
        for item in menu.items where !item.isSeparatorItem && !item.isHidden {
            if let sub = item.submenu {
                out += commands(in: sub, path: path.isEmpty && menu.supermenu == nil ? item.title : path)
            } else if item.action != nil && item.action != #selector(AppDelegate.openPalette(_:)) {
                out.append(command(item, menu: path))
            }
        }
        return out
    }

    /// A menu item as a command. It runs as the menu does: to the target of the item, or else
    /// through the responder chain from the key window, for example to the editor.
    static func command(_ item: NSMenuItem, menu: String) -> PaletteCommand {
        PaletteCommand(title: item.title, menu: menu, key: keyLabel(item), source: item) { [weak item] in
            guard let item, let action = item.action else { return }
            NSApp.sendAction(action, to: item.target, from: item)
        }
    }

    /// The key of a menu item as the menus show it, such as "⇧⌘T".
    static func keyLabel(_ item: NSMenuItem) -> String {
        let key = item.keyEquivalent
        if key.isEmpty { return "" }
        var mods = item.keyEquivalentModifierMask
        if key.count == 1, let c = key.first, c.isUppercase { mods.insert(.shift) }
        var s = ""
        if mods.contains(.control) { s += "⌃" }
        if mods.contains(.option) { s += "⌥" }
        if mods.contains(.shift) { s += "⇧" }
        if mods.contains(.command) { s += "⌘" }
        switch key {
        case "\u{8}", "\u{7f}": s += "⌫"
        case "\r": s += "↩"
        case " ": s += "Space"
        case "\u{1b}": s += "⎋"
        case "\t": s += "⇥"
        case String(UnicodeScalar(NSUpArrowFunctionKey)!): s += "↑"
        case String(UnicodeScalar(NSDownArrowFunctionKey)!): s += "↓"
        case String(UnicodeScalar(NSLeftArrowFunctionKey)!): s += "←"
        case String(UnicodeScalar(NSRightArrowFunctionKey)!): s += "→"
        default: s += key.uppercased()
        }
        return s
    }
}
