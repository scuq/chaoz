import ChaozCore
import ChaozShared
import UIKit
import UniformTypeIdentifiers

/// The share extension (F114): text, web addresses, and images from another app become one new
/// note at the top of All Notes, with no question (principle 2). The extension writes to the
/// store in the App Group container; the app sees the write and syncs it.
open class ChaozShareViewController: UIViewController {
    private let label = UILabel()

    override open func viewDidLoad() {
        super.viewDidLoad()
        label.text = "Saving…"
        label.font = .preferredFont(forTextStyle: .headline)
        label.textAlignment = .center
        label.backgroundColor = .secondarySystemBackground
        label.layer.cornerRadius = 14
        label.clipsToBounds = true
        label.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(label)
        NSLayoutConstraint.activate([
            label.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            label.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            label.widthAnchor.constraint(equalToConstant: 220),
            label.heightAnchor.constraint(equalToConstant: 64),
        ])
        Task { await capture() }
    }

    private func capture() async {
        let items = extensionContext?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
        let (text, urls, images) = await Self.read(items)
        do {
            let store = try ChaozStore.open(path: StoreLocation.defaultStore().path)
            let id = try QuickCapture.save(text: text, urls: urls, images: images, in: store)
            label.text = id == nil ? "Nothing to save" : "Saved to chaoz"
            try? await Task.sleep(for: .milliseconds(600))
            extensionContext?.completeRequest(returningItems: nil)
        } catch {
            label.text = "Not saved"
            let alert = UIAlertController(title: "The note was not saved", message: "\(error)", preferredStyle: .alert)
            alert.addAction(UIAlertAction(title: "OK", style: .default) { _ in
                self.extensionContext?.cancelRequest(withError: error)
            })
            present(alert, animated: true)
        }
    }

    /// The text, the web addresses, and the images of the shared items.
    static func read(_ items: [NSExtensionItem]) async -> (String?, [URL], [QuickCapture.Image]) {
        var texts: [String] = []
        var urls: [URL] = []
        var images: [QuickCapture.Image] = []
        for item in items {
            if let t = item.attributedContentText?.string, !t.isEmpty { texts.append(t) }
            for p in item.attachments ?? [] {
                if p.hasItemConformingToTypeIdentifier(UTType.image.identifier) {
                    if let i = await image(p) { images.append(i) }
                } else if p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
                    if let u = await object(p, URL.self), !u.isFileURL {
                        urls.append(u)
                    }
                } else if p.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                    if let t = await object(p, String.self), !texts.contains(t) {
                        texts.append(t)
                    }
                }
            }
        }
        return (texts.isEmpty ? nil : texts.joined(separator: "\n"), urls, images)
    }

    /// The object of a provider, such as a URL or a String, or nil.
    static func object<T: _ObjectiveCBridgeable>(_ p: NSItemProvider, _ type: T.Type) async -> T? where T._ObjectiveCType: NSItemProviderReading {
        await withCheckedContinuation { c in
            _ = p.loadObject(ofClass: type) { o, _ in c.resume(returning: o) }
        }
    }

    /// An image as PNG, JPEG, or GIF, which each client shows. A different format, such as the
    /// HEIC of the camera, becomes JPEG.
    static func image(_ p: NSItemProvider) async -> QuickCapture.Image? {
        let type = p.registeredContentTypes.first { $0.conforms(to: .image) } ?? .image
        let data: Data? = await withCheckedContinuation { c in
            _ = p.loadDataRepresentation(for: type) { d, _ in c.resume(returning: d) }
        }
        guard let data else { return nil }
        let base = (p.suggestedName ?? "image") as NSString
        if [UTType.png, .jpeg, .gif].contains(where: { type.conforms(to: $0) }) {
            let ext = type.preferredFilenameExtension ?? "png"
            return QuickCapture.Image(data: data, name: base.pathExtension.isEmpty ? "\(base).\(ext)" : base as String)
        }
        guard let jpeg = UIImage(data: data)?.jpegData(compressionQuality: 0.85) else { return nil }
        return QuickCapture.Image(data: jpeg, name: "\(base.deletingPathExtension).jpg")
    }
}
