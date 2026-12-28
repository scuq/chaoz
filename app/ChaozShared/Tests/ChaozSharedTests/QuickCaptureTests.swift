import ChaozCore
import Foundation
import Testing
@testable import ChaozShared

/// F114: quick capture of the share extension.
@Suite struct QuickCaptureTests {
    /// A PNG of one pixel.
    static let png = Data(base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")!

    func scratch() throws -> (URL, String) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return (dir, dir.appendingPathComponent("chaoz.db").path)
    }

    @Test func theTextHasTheTextThenTheNewAddressesThenTheImages() {
        let a = URL(string: "https://example.com/a")!, b = URL(string: "https://example.com/b")!
        #expect(QuickCapture.text(text: "  Read this https://example.com/a \n", urls: [a, b], images: ["![x](att:1)"])
            == "Read this https://example.com/a\nhttps://example.com/b\n![x](att:1)")
        #expect(QuickCapture.text(text: nil, urls: [a], images: []) == "https://example.com/a")
        #expect(QuickCapture.text(text: " ", urls: [], images: []).isEmpty)
    }

    @Test func aCaptureIsANewNoteAtTheTopWithItsImage() throws {
        let (dir, path) = try scratch()
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: path)
        _ = try store.create(position: .firstIn(parent: rootId()), text: "Older")
        let id = try #require(try QuickCapture.save(text: "A thought", urls: [], images: [.init(data: Self.png, name: "photo [1].png")], in: store))
        #expect(try store.notes(filter: .all, limit: 10).first == id)
        let text = try store.get(id: id).text
        #expect(text.hasPrefix("A thought\n![photo 1.png](att:"), "\(text)")
        let hash = try #require(text.split(separator: ":").last?.dropLast())
        #expect(store.attachmentPath(hash: String(hash)) != nil, "the store keeps the bytes")
        #expect(try QuickCapture.save(text: "", urls: [], images: [], in: store) == nil, "an empty capture makes no note")
    }

    /// The share extension and the app have their own handles on the store and write at once.
    @Test func twoProcessesWriteAtTheSameTimeWithNoError() async throws {
        let (dir, path) = try scratch()
        defer { try? FileManager.default.removeItem(at: dir) }
        let app = try ChaozStore.open(path: path)
        let share = try ChaozStore.open(path: path)
        let n = 100
        async let a: Int = Task.detached {
            (0..<n).reduce(0) { c, i in c + ((try? app.create(position: .firstIn(parent: rootId()), text: "app \(i)")) != nil ? 1 : 0) }
        }.value
        async let b: Int = Task.detached {
            (0..<n).reduce(0) { c, i in c + ((try? QuickCapture.save(text: "share \(i)", urls: [], images: [.init(data: Self.png, name: "p.png")], in: share)) != nil ? 1 : 0) }
        }.value
        let (wa, wb) = await (a, b)
        #expect(wa == n && wb == n, "each write succeeds: app \(wa), share \(wb)")
        #expect(try app.notes(filter: .all, limit: 1000).count == 2 * n)
    }
}
