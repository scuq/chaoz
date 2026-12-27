import ChaozMobileUI
import SwiftUI

// The iOS app of chaoz (F112, ADR-048). The model and the views are in the package
// ChaozMobileUI; this target only starts them. scripts/ios-project.py writes the project.

@main
struct ChaozApp: App {
    @State private var model: NotesModel?
    @State private var failure: String?

    init() {
        Fonts.register()
        do {
            _model = State(initialValue: try NotesModel.openDefault())
        } catch {
            _failure = State(initialValue: "\(error)")
        }
    }

    var body: some Scene {
        WindowGroup {
            if let model {
                RootView(model: model)
            } else {
                ContentUnavailableView("The notes did not open", systemImage: "exclamationmark.triangle",
                                       description: Text(failure ?? ""))
            }
        }
    }
}
