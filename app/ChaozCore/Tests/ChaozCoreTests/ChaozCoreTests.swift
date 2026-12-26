import ChaozCore
import Foundation
import Testing

final class Seen: StoreObserver, @unchecked Sendable {
    private let lock = NSLock()
    private var ids: [String] = []
    func itemsChanged(ids: [String]) {
        lock.withLock { self.ids.append(contentsOf: ids) }
    }
    var all: [String] { lock.withLock { ids } }
}

func tempStore() throws -> (ChaozStore, URL) {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    return (try ChaozStore.open(path: dir.appendingPathComponent("s.db").path), dir)
}

@Test func swiftOpensChangesAndSearchesItems() throws {
    let (store, dir) = try tempStore()
    defer { try? FileManager.default.removeItem(at: dir) }
    let seen = Seen()
    store.setObserver(observer: seen)

    let id = try store.create(position: .lastIn(parent: rootId()), text: "buy milk 😀")
    #expect(seen.all.contains(id))
    try store.saveText(id: id, change: .splice(at: 4, delete: 4, insert: "oat milk"))
    #expect(try store.get(id: id).text == "buy oat milk 😀")

    let hits = try store.search(query: "oa", limit: 10, includeTrash: false)
    #expect(hits.map(\.item) == [id])
    #expect(hits[0].position == 4 && hits[0].length == 3)

    try store.setState(id: id, state: .done)
    #expect(try store.get(id: id).state == .done)

    try store.delete(id: id)
    #expect(try store.inTrash(id: id))
    #expect(try store.search(query: "oat ", limit: 10, includeTrash: false).isEmpty)
    try store.restore(id: id)
    #expect(try store.children(parent: rootId()) == [id])
    try store.maintain()
}

@Test func errorsCrossTheInterface() throws {
    let (store, dir) = try tempStore()
    defer { try? FileManager.default.removeItem(at: dir) }
    #expect(throws: ChaozError.self) { try store.get(id: "not an id") }
    let a = try store.create(position: .lastIn(parent: rootId()), text: "a")
    let b = try store.create(position: .lastIn(parent: a), text: "b")
    do {
        try store.moveItem(id: a, position: .lastIn(parent: b))
        Issue.record("a move into a child must fail")
    } catch ChaozError.Cycle(let cycleId) {
        #expect(cycleId == a)
    }
}

#if os(iOS)
@Test func theStoreOnIOSIsOneFileThatOpens() throws {
    let db = StoreLocation.defaultStore()
    #expect(db.lastPathComponent == "chaoz.db")
    #expect(FileManager.default.fileExists(atPath: db.deletingLastPathComponent().path))
}
#else
@Test func theStoreIsInApplicationSupportOfTheRealHome() {
    let db = StoreLocation.defaultStore().path
    #expect(db == StoreLocation.realHome().path + "/Library/Application Support/chaoz/chaoz.db")
    #expect(!db.contains("/Library/Containers/"), "not in the container of the app")
}
#endif

@Test func backUpAllNotesWritesOneZip() throws {
    let (store, dir) = try tempStore()
    defer { try? FileManager.default.removeItem(at: dir) }
    let png = Data([0x89, 0x50, 0x4E, 0x47] + Array(repeating: 7, count: 40))
    let a = try store.putAttachment(data: png)
    _ = try store.create(position: .lastIn(parent: rootId()), text: "Trip\n![map](att:\(a.hash))")
    _ = try store.create(position: .lastIn(parent: rootId()), text: "Plan #work")
    let zip = dir.appendingPathComponent("backup.zip")
    let b = try store.backup(path: zip.path)
    #expect(b.notes == 2 && b.attachments == 1 && b.missing == 0)
    let bytes = try Data(contentsOf: zip)
    #expect(UInt64(bytes.count) == b.bytes)
    #expect(bytes.prefix(4) == Data([0x50, 0x4B, 0x03, 0x04]))
    #expect(!FileManager.default.fileExists(atPath: dir.appendingPathComponent("backup.zip.part").path))
    let text = String(decoding: bytes, as: UTF8.self)
    #expect(text.contains("attachments/\(a.hash).png") && text.contains("chaoz-backup.json"))
}
