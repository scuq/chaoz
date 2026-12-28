import AppIntents
import SwiftUI
import WidgetKit

/// The widget New Note on the Home Screen and the Lock Screen (F114): one tap opens the app
/// with a new note and the keyboard up.
public struct NewNoteWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        StaticConfiguration(kind: "at.73c.chaoz.newNote", provider: NewNoteTimeline()) { _ in
            NewNoteWidgetView()
        }
        .configurationDisplayName("New Note")
        .description("A new note with the keyboard up.")
        .supportedFamilies([.systemSmall, .accessoryCircular, .accessoryRectangular])
    }
}

/// The widget shows no data, so its timeline has one entry and never changes.
struct NewNoteTimeline: TimelineProvider {
    struct Entry: TimelineEntry { let date: Date }

    func placeholder(in context: Context) -> Entry { Entry(date: .now) }
    func getSnapshot(in context: Context, completion: @escaping (Entry) -> Void) { completion(Entry(date: .now)) }
    func getTimeline(in context: Context, completion: @escaping (Timeline<Entry>) -> Void) {
        completion(Timeline(entries: [Entry(date: .now)], policy: .never))
    }
}

struct NewNoteWidgetView: View {
    @Environment(\.widgetFamily) private var family

    var body: some View {
        Button(intent: NewNoteIntent()) {
            switch family {
            case .accessoryCircular:
                Image(systemName: "square.and.pencil").font(.title2)
            case .accessoryRectangular:
                Label("New Note", systemImage: "square.and.pencil").font(.headline)
            default:
                VStack(alignment: .leading, spacing: 8) {
                    Image(systemName: "square.and.pencil").font(.largeTitle).foregroundStyle(Noir.bloodRed)
                    Spacer()
                    Text("New Note").font(.headline).foregroundStyle(Noir.text)
                    Text("chaoz").font(.caption).foregroundStyle(Noir.secondaryText)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            }
        }
        .buttonStyle(.plain)
        .containerBackground(for: .widget) { Noir.background }
    }
}

/// The control New Note for the Control Center, the Lock Screen, and the Action button (F114).
public struct NewNoteControl: ControlWidget {
    public init() {}

    public var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "at.73c.chaoz.newNote.control") {
            ControlWidgetButton(action: NewNoteIntent()) {
                Label("New Note", systemImage: "square.and.pencil")
            }
        }
        .displayName("New Note")
        .description("Opens chaoz with a new note and the keyboard up.")
    }
}
