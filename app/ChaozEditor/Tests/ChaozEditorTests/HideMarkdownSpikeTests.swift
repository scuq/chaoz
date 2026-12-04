import AppKit
import ChaozEditor
import Testing

/// Spike F007: hide the Markdown characters outside the line of the cursor. Prints the times
/// and saves pictures of the window to the temporary folder.
@MainActor
@Suite(.serialized) struct HideMarkdownSpikeTests {
    func ms(_ f: () -> Void) -> Double {
        let t = CACurrentMediaTime()
        f()
        return (CACurrentMediaTime() - t) * 1000
    }

    func stats(_ v: [Double]) -> String {
        let s = v.sorted()
        return String(format: "median %.2f ms, p99 %.2f ms, max %.2f ms", s[s.count / 2],
                      s[min(s.count - 1, Int((Double(s.count - 1) * 0.99).rounded()))], s.last!)
    }

    func snapshot(_ h: Host, _ name: String) {
        let v = h.window.contentView!
        guard let rep = v.bitmapImageRepForCachingDisplay(in: v.bounds) else { return }
        v.cacheDisplay(in: v.bounds, to: rep)
        let path = NSTemporaryDirectory() + "chaoz-hide-\(name).png"
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
        print("spike: picture \(path)")
    }

    func host(hide: Bool) -> Host {
        let e = TextKit2Editor(reading: ReadingSettings(hidesMarkdown: hide))
        let h = Host(e, size: NSSize(width: 700, height: 420))
        e.open("warm", at: 0)
        e.flush()
        return h
    }

    static let sample = """
    # Heading one
    Text with **bold**, *italic*, `code`, and a [link](https://example.com) here.
    ## Heading two
    - [ ] a task with **bold**
    > a quote with *italic*
    Last line with **two** **bold** words.
    """

    @Test func theMarksHideOutsideTheCursorLineAndTheTextStays() {
        let h = host(hide: true)
        defer { h.close() }
        let e = h.editor
        e.open(Self.sample, at: 0)
        e.flush()
        snapshot(h, "cursor-on-heading")
        let line2 = (Self.sample as NSString).range(of: "Text with").location
        e.selection = EditorSelection(location: line2 + 12)
        e.flush()
        snapshot(h, "cursor-on-line-2")
        #expect(e.text == Self.sample)
        // Down and up through all lines: the cursor index stays in the text and each line shows.
        e.selection = EditorSelection(location: 0)
        var seen: [Int] = []
        for _ in 0..<6 {
            e.simulate(.down)
            e.flush()
            seen.append(e.selection.location)
        }
        print("spike: cursor after each Down: \(seen)")
        #expect(seen == seen.sorted())
        #expect(e.takeChanges().isEmpty)
    }

    /// Down from a line into a line with hidden marks keeps the x of the cursor.
    @Test func theCursorKeepsItsXWhenTheMarksShow() {
        let text = "Plain words in the first line of this note\n**Bold** and **more bold** and *it* text\nplain"
        for hide in [false, true] {
            let e = TextKit2Editor(reading: ReadingSettings(hidesMarkdown: hide))
            let h = Host(e, size: NSSize(width: 700, height: 300))
            defer { h.close() }
            e.open(text, at: 30)
            e.flush()
            let before = e.caretX ?? 0
            e.simulate(.down)
            e.flush()
            let after = e.caretX ?? 0
            print(String(format: "spike: hide %@: x before Down %.1f, after %.1f, drift %.1f points",
                         hide ? "on " : "off", before, after, after - before))
            #expect(abs(after - before) < 8, "drift \(after - before)")
            e.simulate(.down)
            e.flush()
            let third = e.caretX ?? 0
            e.simulate(.up)
            e.flush()
            let second = e.caretX ?? 0
            e.simulate(.up)
            e.flush()
            print(String(format: "spike: hide %@: x on line 3 %.1f, back on line 2 %.1f, on line 1 %.1f, sel %d",
                         hide ? "on " : "off", third, second, e.caretX ?? 0, e.selection.location))
            if hide {
                // Plain NSTextView loses the x of a run of Up and Down sent by a test; the user
                // does not see that. The run with hidden marks keeps it.
                #expect(abs((e.caretX ?? 0) - before) < 2, "back on the first line at the same x")
            }
            #expect(e.text == text)
        }
    }

    @Test func timesWithTheOptionOnAndOff() {
        let (text, longAt) = testNote(words: 100_000, longParagraphWords: 2_000)
        let length = (text as NSString).length
        for hide in [false, true] {
            var open: [Double] = []
            var middle: [Double] = []
            for _ in 0..<5 {
                let h = host(hide: hide)
                open.append(ms { h.editor.open(text, at: 0); h.editor.flush() })
                h.close()
                let h2 = host(hide: hide)
                middle.append(ms { h2.editor.open(text, at: length / 2); h2.editor.flush() })
                h2.close()
            }
            let h = host(hide: hide)
            let e = h.editor
            e.open(text, at: length / 3)
            e.flush()
            var moves: [Double] = []
            for _ in 0..<60 { moves.append(ms { e.simulate(.down); e.flush() }) }
            var short: [Double] = []
            for ch in "typing in a normal line **bold** " { short.append(ms { e.simulate(.type(String(ch))); e.flush() }) }
            e.open(text, at: longAt + 7_000)
            e.flush()
            var long: [Double] = []
            for ch in "the quick brown fox writes a **bold** and *italic* note " {
                long.append(ms { e.simulate(.type(String(ch))); e.flush() })
            }
            h.close()
            let tag = hide ? "hide on " : "hide off"
            print("spike: \(tag) open at start: \(stats(open))")
            print("spike: \(tag) open in the middle: \(stats(middle))")
            print("spike: \(tag) Down to the next line: \(stats(moves))")
            print("spike: \(tag) key in a normal line: \(stats(short))")
            print("spike: \(tag) key in a paragraph of 2,000 words: \(stats(long))")
        }
    }
}
