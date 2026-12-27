import CoreText
import Foundation
import SwiftUI

/// The fonts of app/Chaoz/Resources/Fonts (principle 6). The app bundle has them in the folder
/// Fonts (scripts/ios-project.py), as the Mac app has them through ATSApplicationFontsPath. The
/// page of the editor loads its own copy through @font-face.
public enum Fonts {
    /// Registers each font of the folder Fonts of the bundle for the process. Call it once at launch.
    public static func register(bundle: Bundle = .main) {
        guard let dir = bundle.url(forResource: "Fonts", withExtension: nil),
              let files = try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil)
        else { return }
        let fonts = files.filter { ["otf", "ttf"].contains($0.pathExtension.lowercased()) }
        CTFontManagerRegisterFontURLs(fonts as CFArray, .process, true, nil)
    }

    /// IBM Plex Sans in the size of the text style, so it follows Dynamic Type. With no
    /// registered font, iOS takes the system font.
    static func plex(_ size: CGFloat, relativeTo style: Font.TextStyle) -> Font {
        .custom("IBM Plex Sans", size: size, relativeTo: style)
    }
}
