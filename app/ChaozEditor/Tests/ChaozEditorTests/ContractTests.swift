import AppKit
import ChaozEditor
import Testing

/// The behaviour of each editor engine, through the protocol only (ADR-006).
@MainActor
@Suite struct ContractTests {
    @Test func theChangesRebuildTheTextAsTheCoreSavesIt() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            let start = "Hello world 😀\n\nsecond line"
            e.open(start, at: 5)
            #expect(e.text == start)
            #expect(e.selection == EditorSelection(location: 5))
            e.simulate(.type(", big"))
            e.simulate(.backspace)
            e.simulate(.backspace)
            e.selection = EditorSelection(location: 13, length: 2)
            e.simulate(.type("🎉"))
            e.selection = EditorSelection(location: 0, length: 5)
            e.perform(.bold)
            e.selection = EditorSelection(location: (e.text as NSString).length)
            e.perform(.heading(2))
            e.perform(.undo)
            e.simulate(.returnKey)
            e.simulate(.type("- item"))
            let changes = e.takeChanges()
            #expect(!changes.isEmpty)
            #expect(apply(changes, to: start) == e.text)
            #expect(e.takeChanges().isEmpty)
            e.open("new", at: 0)
            #expect(e.takeChanges().isEmpty, "open is not a change")
        }
    }

    @Test func commandsChangeTheMarkdownAndUndoRestoresIt() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            e.open("make this bold", at: 0)
            e.selection = EditorSelection(location: 10, length: 4)
            e.perform(.bold)
            #expect(e.text == "make this **bold**")
            #expect(e.selection == EditorSelection(location: 12, length: 4))
            e.perform(.bold)
            #expect(e.text == "make this bold")
            e.perform(.heading(1))
            #expect(e.text == "# make this bold")
            e.perform(.heading(1))
            #expect(e.text == "make this bold")
            e.perform(.task)
            #expect(e.text == "- [ ] make this bold")
            nextEvent()
            e.perform(.toggleDone)
            #expect(e.text == "- [x] make this bold")
            nextEvent()
            e.perform(.undo)
            #expect(e.text == "- [ ] make this bold")
            e.perform(.redo)
            #expect(e.text == "- [x] make this bold")
            e.open("a\nb", at: 0)
            e.selection = EditorSelection(location: 0, length: 3)
            e.perform(.quote)
            #expect(e.text == "> a\n> b")
            e.selection = EditorSelection(location: 2, length: 1)
            e.perform(.link)
            #expect(e.text == "> [a]()\n> b")
            #expect(e.selection == EditorSelection(location: 6))
        }
    }

    @Test func theOwnerGetsTheKeysThatItTakes() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            let owner = Owner()
            e.delegate = owner
            e.open("text", at: 4)
            owner.take = [.returnKey, .tab, .shiftTab, .escape, .backspaceAtStart]
            e.simulate(.returnKey)
            e.simulate(.tab)
            e.simulate(.shiftTab)
            e.simulate(.escape)
            #expect(e.text == "text")
            e.simulate(.backspace)
            #expect(e.text == "tex", "backspace not at the start is normal")
            e.selection = EditorSelection(location: 0)
            e.simulate(.backspace)
            #expect(owner.keys == [.returnKey, .tab, .shiftTab, .escape, .backspaceAtStart])
            owner.take = []
            e.selection = EditorSelection(location: 3)
            e.simulate(.returnKey)
            #expect(e.text == "tex\n", "a key that the owner does not take does the normal thing")
            #expect(owner.changed > 0)
        }
    }

    @Test func returnContinuesAListAndAnEmptyItemEndsIt() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            e.open("", at: 0)
            e.simulate(.type("* one"))
            e.simulate(.returnKey)
            e.simulate(.type("two"))
            e.simulate(.returnKey)
            e.simulate(.returnKey)
            e.simulate(.type("after"))
            #expect(e.text == "* one\n* two\nafter")
            #expect(apply(e.takeChanges(), to: "") == e.text)
            let owner = Owner()
            owner.take = [.returnKey]
            e.delegate = owner
            e.simulate(.returnKey)
            #expect(e.text == "* one\n* two\nafter", "the owner can take Return first")
        }
    }

    @Test func theCursorLeavesAtTheEdgesWithItsPosition() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            let owner = Owner()
            e.delegate = owner
            e.open("first line\nsecond line\nthird line", at: 4)
            e.flush()
            e.simulate(.up)
            #expect(owner.edges.count == 1)
            #expect(owner.edges.first?.0 == .top)
            let x = owner.edges.first?.1 ?? 0
            #expect(x > 0)
            e.selection = EditorSelection(location: 14)
            e.simulate(.up)
            e.simulate(.down)
            #expect(owner.edges.count == 1, "a line in the middle does not leave")
            e.selection = EditorSelection(location: 26)
            e.simulate(.down)
            #expect(owner.edges.last?.0 == .bottom)
            e.placeCaret(at: .bottom, x: x)
            #expect(e.selection == EditorSelection(location: 27), "the same x on the last line")
            e.placeCaret(at: .top, x: 0)
            #expect(e.selection == EditorSelection(location: 0))
        }
    }

    @Test func stylesFollowTheMarkdownAndCodeBlocks() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            e.open("# Title\n\nsome **bold** and *it*\n\n```\n**not bold**\n```\nafter **x**\n- [x] done", at: 0)
            #expect(e.styles(at: 3).contains(.heading(1)))
            #expect(e.styles(at: 17).contains(.strong))
            #expect(e.styles(at: 29).contains(.emphasis))
            let code = (e.text as NSString).range(of: "not bold").location
            #expect(e.styles(at: code) == [.codeBlock])
            let after = (e.text as NSString).range(of: "x**").location
            #expect(e.styles(at: after).contains(.strong))
            let done = (e.text as NSString).range(of: "done").location
            #expect(e.styles(at: done).contains(.doneText))

            // A new fence changes the lines after it, and its removal changes them back.
            e.open("intro\n**bold**", at: 0)
            e.simulate(.type("```\n"))
            e.flush()
            #expect(e.styles(at: 12) == [.codeBlock])
            e.perform(.undo)
            e.flush()
            #expect(e.styles(at: 8).contains(.strong))
        }
    }

    @Test func openAtALocationShowsIt() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            let text = (0..<3000).map { "line \($0) with some words in it" }.joined(separator: "\n")
            let target = (text as NSString).range(of: "line 2100 ").location
            e.open(text, at: target)
            e.flush()
            #expect(e.isVisible(target))
            #expect(!e.isVisible(0))
            #expect(e.selection == EditorSelection(location: target))
            e.open(text, at: 0)
            e.flush()
            #expect(e.isVisible(0))
        }
    }

    @Test func themeAndReadingSettingsKeepTheText() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor
            e.open("# Text\n\nbody", at: 2)
            e.theme = .dark
            e.reading = ReadingSettings(fontSize: 20, lineHeight: 1.6, lineWidth: 60)
            e.flush()
            #expect(e.text == "# Text\n\nbody")
            #expect(e.selection == EditorSelection(location: 2))
            #expect(e.takeChanges().isEmpty)
            #expect(e.styles(at: 3).contains(.heading(1)))
        }
    }

    // A web view for each row of the outliner is not in the spike F065.
    @Test(.disabled(if: engine == "web", "one WKWebView for each row is too heavy"))
    func manySmallEditorsCanBeOpenAtOnce() async {
        await onRunLoop {
            let h = Host(makeEditor())
            defer { h.close() }
            let stack = NSStackView()
            stack.orientation = .vertical
            let n = 300
            let t0 = CACurrentMediaTime()
            var rows: [any NoteEditor] = []
            for i in 0..<n {
                let e = makeEditor(scrolls: false)
                e.open("- item \(i) with **bold** text", at: 0)
                stack.addArrangedSubview(e.view)
                rows.append(e)
            }
            h.window.contentView!.addSubview(stack)
            stack.frame = NSRect(x: 0, y: 0, width: 600, height: 20_000)
            h.window.contentView!.layoutSubtreeIfNeeded()
            let ms = (CACurrentMediaTime() - t0) * 1000
            #expect(rows[n - 1].text == "- item \(n - 1) with **bold** text")
            #expect(ms / Double(n) < 5, "about \(Int(ms / Double(n) * 1000)) µs for each row")
            stack.removeFromSuperview()
        }
    }
}
