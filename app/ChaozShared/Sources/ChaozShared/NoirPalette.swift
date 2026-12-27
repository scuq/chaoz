import Foundation

/// The colors of the app interface, the noir themes of ADR-018, as sRGB hex values for the light
/// and the dark appearance. The Mac app makes NSColor from them (Noir.swift of ChaozApp), the iOS
/// app UIColor (Noir.swift of ChaozMobileUI).
public enum NoirPalette {
    public struct Pair: Equatable, Sendable {
        public let light: UInt32
        public let dark: UInt32
    }

    /// The background of the editor and the window: Paper / Pitch Black.
    public static let background = Pair(light: 0xFAF9F6, dark: 0x080808)
    /// The palette and other panels: Canvas / Graphite.
    public static let panel = Pair(light: 0xF4F3EF, dark: 0x171717)
    /// The sidebar: Sidebar / Graphite.
    public static let sidebar = Pair(light: 0xEAE9E5, dark: 0x171717)
    /// A selected row.
    public static let selectedRow = Pair(light: 0xDCDBD6, dark: 0x292929)
    /// Black Ink / Paper.
    public static let text = Pair(light: 0x141414, dark: 0xD4D4D4)
    /// Small secondary text in lists. Ash on dark; on light, Ash has too little contrast, so a mix
    /// of Ash and Black Ink.
    public static let secondaryText = Pair(light: 0x55544F, dark: 0x808080)
    /// The one accent.
    public static let bloodRed = Pair(light: 0xC91C2B, dark: 0xE52232)

    /// The red, green, and blue parts of a hex value, from 0 to 1.
    public static func rgb(_ hex: UInt32) -> (red: Double, green: Double, blue: Double) {
        (Double(hex >> 16 & 0xFF) / 255, Double(hex >> 8 & 0xFF) / 255, Double(hex & 0xFF) / 255)
    }
}
