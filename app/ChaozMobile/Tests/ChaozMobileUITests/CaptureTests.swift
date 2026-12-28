@testable import ChaozCapture
import ChaozCore
import ChaozShared
import Testing
import UIKit
import UniformTypeIdentifiers
@testable import ChaozMobileUI

/// F114: the share extension and New Note.
@MainActor
@Suite(.serialized) struct CaptureTests {
    /// The items of a share from Safari with a selection, and from Photos with a photo.
    @Test func theShareReadsTextAddressesAndImages() async throws {
        let page = NSExtensionItem()
        page.attributedContentText = NSAttributedString(string: "A good read")
        page.attachments = [NSItemProvider(object: URL(string: "https://example.com/post")! as NSURL),
                            NSItemProvider(object: "A good read" as NSString)]
        let photo = NSExtensionItem()
        let png = UIGraphicsImageRenderer(size: CGSize(width: 4, height: 4)).pngData { c in
            UIColor.red.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        }
        let image = NSItemProvider(item: png as NSData, typeIdentifier: UTType.png.identifier)
        image.suggestedName = "IMG_0001"
        let heic = NSItemProvider(item: UIImage(data: png)!.heicData()! as NSData, typeIdentifier: UTType.heic.identifier)
        heic.suggestedName = "IMG_0002.HEIC"
        photo.attachments = [image, heic]

        let (text, urls, images) = await ChaozShareViewController.read([page, photo])
        #expect(text == "A good read", "the same text from the item and its provider counts once")
        #expect(urls == [URL(string: "https://example.com/post")!])
        #expect(images.map(\.name) == ["IMG_0001.png", "IMG_0002.jpg"], "HEIC becomes JPEG, which each client shows")
        #expect(images.first?.data == png)
        #expect(images.last.flatMap { UIImage(data: $0.data) } != nil)
    }

    /// The widget, the control, and the Action button ask for a new note; the app makes it once.
    @Test func newNoteOpensANewNoteForTyping() async throws {
        try await onRunLoop {
            let f = try Fixture(size: CGSize(width: 390, height: 844))
            defer { f.close() }
            _ = try f.note("Older note")
            f.model.reload()
            CaptureRequests.requestNewNote()
            #expect(until { f.model.selection != nil }, "the app takes the request")
            let id = try #require(f.model.selection)
            #expect(f.model.rows.first?.id == id, "the new note is at the top")
            #expect((try? f.store.get(id: id).text) == "")
            #expect(!CaptureRequests.take(), "the request is gone")
            // A second request while the new note is still empty keeps the same note.
            CaptureRequests.requestNewNote()
            #expect(until { !CaptureRequests.take() })
            #expect(f.model.selection == id)
            #expect(try f.store.notes(filter: .all, limit: 10).count == 2)
        }
    }
}
