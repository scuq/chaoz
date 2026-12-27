import ChaozEditor
import SwiftUI
import UIKit

/// The one WebEditor of the app in a SwiftUI view. The app keeps the editor for its life (ADR-041):
/// each new host takes the view of the editor into its own container, so that a push or a pop
/// on the iPhone does not make a second web view.
struct EditorHost: UIViewRepresentable {
    let editor: WebEditor

    func makeUIView(context: Context) -> UIView {
        let container = UIView()
        container.backgroundColor = .clear
        attach(to: container)
        return container
    }

    func updateUIView(_ container: UIView, context: Context) {
        attach(to: container)
    }

    private func attach(to container: UIView) {
        let v = editor.view
        guard v.superview !== container else { return }
        v.removeFromSuperview()
        v.translatesAutoresizingMaskIntoConstraints = false
        container.addSubview(v)
        NSLayoutConstraint.activate([
            v.topAnchor.constraint(equalTo: container.topAnchor),
            v.bottomAnchor.constraint(equalTo: container.bottomAnchor),
            v.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            v.trailingAnchor.constraint(equalTo: container.trailingAnchor),
        ])
    }
}
