import ChaozEditor
import SwiftUI

/// The keys of the Mac app on a hardware keyboard of the iPad (principle 5). SwiftUI gives each
/// shortcut to UIKit as a UIKeyCommand, and the iPad shows them when the user holds Command.
/// Bold (⌘B), Italic (⌘I), and Done (⌘↩) are keys of the page itself: they are not here, else a
/// key would run twice.
struct KeyCommands: View {
    let model: NotesModel
    var searching: FocusState<Bool>.Binding

    /// The title, the key, the modifiers, and the action of each command.
    static func commands(_ model: NotesModel, search: @escaping () -> Void) -> [(String, KeyEquivalent, EventModifiers, () -> Void)] {
        var list: [(String, KeyEquivalent, EventModifiers, () -> Void)] = [
            ("New Note", "n", .command, { model.newNote() }),
            ("Search in Sidebar", "f", [.command, .shift], search),
            ("Move Note to Trash", .delete, .command, { model.trashNote() }),
            ("Archive Note", "a", [.command, .control], { model.toggleArchived() }),
            ("Convert to Outline", "o", [.command, .shift], { model.toggleOutline() }),
            ("Code", "e", .command, { model.perform(.code) }),
            ("Link", "l", .command, { model.perform(.link) }),
            ("Task", "t", .command, { model.perform(.task) }),
            ("Bulleted List", "8", .command, { model.perform(.bulletList) }),
        ]
        for n in 1...6 {
            list.append(("Heading \(n)", KeyEquivalent(Character("\(n)")), .command, { model.perform(.heading(n)) }))
        }
        return list
    }

    var body: some View {
        ZStack {
            ForEach(Array(Self.commands(model, search: { searching.wrappedValue = true }).enumerated()), id: \.offset) { _, c in
                Button(c.0, action: c.3).keyboardShortcut(c.1, modifiers: c.2)
            }
        }
        .opacity(0)
        .accessibilityHidden(true)
    }
}
