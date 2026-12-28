import ChaozShared
import SwiftUI
import UIKit

/// The colors of the interface on iOS, in the app and the widget (F114): the noir themes of
/// ADR-018 from NoirPalette of ChaozShared, for the light and the dark appearance.
public enum Noir {
    static func color(_ p: NoirPalette.Pair) -> Color {
        Color(UIColor { t in
            let c = NoirPalette.rgb(t.userInterfaceStyle == .dark ? p.dark : p.light)
            return UIColor(red: c.red, green: c.green, blue: c.blue, alpha: 1)
        })
    }

    public static let background = color(NoirPalette.background)
    public static let sidebar = color(NoirPalette.sidebar)
    public static let selectedRow = color(NoirPalette.selectedRow)
    public static let text = color(NoirPalette.text)
    public static let secondaryText = color(NoirPalette.secondaryText)
    public static let bloodRed = color(NoirPalette.bloodRed)
}
