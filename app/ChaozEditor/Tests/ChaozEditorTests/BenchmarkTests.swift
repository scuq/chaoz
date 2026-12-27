import Foundation
import QuartzCore
import ChaozEditor
import Testing

/// The editor benchmarks of principle 1, through the protocol. Run them in release
/// on the reference Mac of F005 and on an iPhone (ADR-048): there the p99 must be inside the budget.
/// CHAOZ_BENCH_SCALE multiplies each budget, for example 0.01 to see that a broken budget fails.
///
/// The iOS Simulator does not represent a phone: on 2026-12-27 its medians of the same benchmark
/// went from 25 ms to 128 ms between three runs, and one key took 659 ms. In the Simulator the
/// median must be inside `simulatorScale` times the budget, to find a large regression, and the
/// p99 is only printed.
@MainActor
@Suite(.serialized) struct BenchmarkTests {
    static let note = testNote(words: 100_000, longParagraphWords: 2_000)
    #if targetEnvironment(simulator)
    static let simulator = true
    #else
    static let simulator = false
    #endif
    static let simulatorScale = 4.0
    static let scale = Double(ProcessInfo.processInfo.environment["CHAOZ_BENCH_SCALE"] ?? "") ?? (simulator ? simulatorScale : 1)

    func ms(_ f: () -> Void) -> Double {
        let t = CACurrentMediaTime()
        f()
        return (CACurrentMediaTime() - t) * 1000
    }

    /// Prints the numbers and gives the value that the budget limits: the p99, or the median in
    /// the Simulator.
    func report(_ name: String, _ samples: [Double], budget: Double) -> Double {
        let s = samples.sorted()
        let p99 = s[min(s.count - 1, Int((Double(s.count - 1) * 0.99).rounded()))]
        let median = s[s.count / 2]
        print(String(format: "bench: %@: median %.2f ms, p99 %.2f ms, max %.2f ms, budget %.1f ms for the %@%@",
                     name, median, p99, s.last!, budget * Self.scale, Self.simulator ? "median" : "p99",
                     Self.simulator ? " (Simulator)" : ""))
        return Self.simulator ? median : p99
    }

    /// A new editor in a window, as the app opens a note. Fonts are loaded before, as at the
    /// cold start of the app.
    func editor() -> Host {
        let h = Host(makeEditor(), size: CGSize(width: 900, height: 1000))
        h.editor.open("warm **up**", at: 0)
        h.editor.flush()
        return h
    }

    @Test func openANoteOf100000WordsAtItsStart() async {
        await onRunLoop {
            var samples: [Double] = []
            for _ in 0..<5 {
                let h = editor()
                samples.append(ms {
                    h.editor.open(Self.note.0, at: 0)
                    h.editor.flush()
                })
                #expect(h.editor.isVisible(0))
                h.close()
            }
            #expect(report("open a note of 100,000 words at its start", samples, budget: 50) <= 50 * Self.scale)
        }
    }

    @Test func openANoteOf100000WordsInTheMiddle() async {
        await onRunLoop {
            let text = Self.note.0
            let length = (text as NSString).length
            var samples: [Double] = []
            for frac in [0.25, 0.5, 0.75, 0.9, 0.5] {
                let h = editor()
                let target = Int(Double(length) * frac)
                samples.append(ms {
                    h.editor.open(text, at: target)
                    h.editor.flush()
                })
                #expect(h.editor.isVisible(target), "the target at \(frac) is on the screen")
                h.close()
            }
            #expect(report("open a note of 100,000 words in the middle", samples, budget: 50) <= 50 * Self.scale)
        }
    }

    @Test func typeInTheMiddleOfAParagraphOf2000Words() async {
        await onRunLoop {
            let (text, longAt) = Self.note
            let h = editor()
            defer { h.close() }
            let e = h.editor
            // About 1,000 words into the paragraph of 2,000 words.
            e.open(text, at: longAt + 7_000)
            e.flush()
            e.focus()
            var samples: [Double] = []
            for ch in "the quick brown fox writes a **bold** and *italic* note with `code` and #tag " {
                samples.append(ms {
                    e.simulate(.type(String(ch)))
                    e.flush()
                })
            }
            #expect(apply(e.takeChanges(), to: text) == e.text)
            // The work of a key without the wait for the next frame: the key, and the layout that
            // isVisible reads. WebKit gives the page frames at 60 Hz on iOS, so there the measure
            // with the frame is one frame (16.7 ms) or more, and the budget limits the work
            // (ADR-049). The Mac keeps the measure with the frame.
            var work: [Double] = []
            for ch in "and a second sentence with more words in it " {
                work.append(ms {
                    e.simulate(.type(String(ch)))
                    _ = e.isVisible(e.selection.location)
                })
            }
            #if os(iOS)
            _ = report("key press in a paragraph of 2,000 words, with the frame (printed only)", samples, budget: 16)
            #expect(report("key press in a paragraph of 2,000 words, the work", work, budget: 16) <= 16 * Self.scale)
            #else
            _ = report("key press in a paragraph of 2,000 words, the work (printed only)", work, budget: 16)
            #expect(report("key press in a paragraph of 2,000 words", samples, budget: 16) <= 16 * Self.scale)
            #endif
        }
    }
}
