import ChaozCapture
import SwiftUI
import WidgetKit

// The widget extension of chaoz (F114): the widget and the Control Center control New Note.
// The code is in the package ChaozCapture.

@main
struct ChaozWidgets: WidgetBundle {
    var body: some Widget {
        NewNoteWidget()
        NewNoteControl()
    }
}
