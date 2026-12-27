import Foundation

/// Calls `onChange` soon after a different process, such as the command-line tool, writes to the
/// store file. Writes go to the write-ahead log, so the watcher watches that file; the caller
/// compares data_version to skip its own writes.
@MainActor
public final class StoreWatcher {
    private let wal: String
    private var source: DispatchSourceFileSystemObject?
    private var pending: DispatchWorkItem?
    private let onChange: () -> Void

    public init(store path: String, onChange: @escaping () -> Void) {
        wal = path + "-wal"
        self.onChange = onChange
        watch()
    }

    private func watch() {
        source?.cancel()
        let fd = open(wal, O_EVTONLY)
        guard fd >= 0 else {
            // The log is not there yet: try again later.
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.watch() }
            return
        }
        let s = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: [.write, .extend, .delete, .rename], queue: .main)
        s.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                guard let self, let source = self.source else { return }
                if !source.data.isDisjoint(with: [.delete, .rename]) {
                    self.watch()
                }
                self.changed()
            }
        }
        s.setCancelHandler { close(fd) }
        source = s
        s.resume()
    }

    /// One call for a burst of writes.
    private func changed() {
        pending?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.onChange() }
        pending = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: w)
    }
}
