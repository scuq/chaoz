import AppKit
import Darwin

/// Modes for the benchmarks and the review of the screens, set by the environment.
enum Measure {
    /// CHAOZ_STARTUP=1: print "startup_ms=..." when the user can type, then quit (principle 1).
    static var startup: Bool { ProcessInfo.processInfo.environment["CHAOZ_STARTUP"] == "1" }
    /// CHAOZ_SNAPSHOT=folder: save pictures of the screens in both themes, then quit.
    static var snapshotFolder: String? { ProcessInfo.processInfo.environment["CHAOZ_SNAPSHOT"] }

    /// In startup mode, prints the time since the start of the process at a point of the start.
    static func lap(_ name: String) {
        if startup { print(String(format: "lap %@ %.1f", name, msSinceProcessStart())) }
    }

    /// Milliseconds since the start of the process, from the kernel.
    static func msSinceProcessStart() -> Double {
        var info = kinfo_proc()
        var size = MemoryLayout<kinfo_proc>.size
        var mib: [Int32] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
        guard sysctl(&mib, 4, &info, &size, nil, 0) == 0 else { return -1 }
        let t = info.kp_proc.p_starttime
        let start = Double(t.tv_sec) + Double(t.tv_usec) / 1_000_000
        return (Date().timeIntervalSince1970 - start) * 1000
    }

    /// Saves a picture of the content of the window.
    @MainActor
    static func snapshot(_ window: NSWindow, to path: String) {
        // Two pixels for each point at least, as on a Retina display, also from a screen with one.
        guard let v = window.contentView?.superview ?? window.contentView else { return }
        let scale = max(2, window.backingScaleFactor)
        let size = v.bounds.size
        guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width * scale), pixelsHigh: Int(size.height * scale),
                                         bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                         colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return }
        rep.size = size
        v.cacheDisplay(in: v.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }
}
