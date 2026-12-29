import Foundation

/// Empties folders into the Trash and leaves the folders in place.
public struct Sweeper {
    public struct Outcome: Equatable {
        public let moved: Int
        public let left: [URL]
        public let undoable: Bool
    }

    public enum Failure: LocalizedError, Equatable {
        case protected(URL)
        case noTrash
        case badAge(String)

        public var errorDescription: String? {
            switch self {
            case .protected(let folder):
                let name = FileManager.default.displayName(atPath: folder.path)
                return "“\(name)” is a system folder. Sweep leaves those alone."
            case .noTrash:
                return "The Trash isn’t available right now."
            case .badAge(let text):
                return "“\(text)” isn’t an age Sweep understands. Use a number and a unit, like 12h, 30d or 2w."
            }
        }
    }

    /// Files that belong to the folder rather than to its contents: Finder's
    /// settings for it, and the placeholders that keep an empty folder in git.
    private static let stays: Set<String> = [".DS_Store", ".localized", "Icon\r", ".gitkeep", ".keep"]

    /// Read along with the directory listing, so that checking these later
    /// costs nothing per item.
    private static let details: [URLResourceKey] = [.isSymbolicLinkKey, .contentModificationDateKey]

    private let protected: Protected
    private let trashes: [Trash]
    private let files = FileManager.default

    /// Each trash is tried in turn until one is available.
    public init(protected: Protected = .system, trashes: [Trash] = [FinderTrash(), DirectTrash()]) {
        self.protected = protected
        self.trashes = trashes
    }

    public func sweep(_ selection: [URL], olderThan age: TimeInterval? = nil) throws -> Outcome {
        let items = try contents(of: selection, olderThan: age)
        guard !items.isEmpty else {
            return Outcome(moved: 0, left: [], undoable: true)
        }
        let trash = try hand(items)
        let left = items.filter(isPresent)
        return Outcome(moved: items.count - left.count, left: left, undoable: trash.undoable)
    }

    /// Everything directly inside the selected folders, or with an age, only
    /// what was last modified at least that long ago. Nothing is listed if
    /// any of the folders is protected.
    public func contents(of selection: [URL], olderThan age: TimeInterval? = nil) throws -> [URL] {
        let cutoff = age.map { Date().addingTimeInterval(-$0) }
        return try outermost(selection).flatMap { folder -> [URL] in
            guard !protected.covers(folder) else {
                throw Failure.protected(folder)
            }
            return try files
                .contentsOfDirectory(at: folder, includingPropertiesForKeys: Self.details)
                .filter { item in
                    !Self.stays.contains(item.lastPathComponent) && cutoff.map { item.lastModified < $0 } ?? true
                }
        }
    }

    /// Drops duplicates and folders that sit inside another selected folder,
    /// since sweeping the outer one already takes them.
    private func outermost(_ selection: [URL]) -> [URL] {
        let folders = selection
            .map(\.canonical)
            .filter(\.isFolder)
            .sorted { $0.pathComponents.lexicographicallyPrecedes($1.pathComponents) }
        return folders.reduce(into: []) { kept, folder in
            if kept.last.map(folder.isWithin) != true {
                kept.append(folder)
            }
        }
    }

    private func hand(_ items: [URL]) throws -> Trash {
        for trash in trashes {
            do {
                try trash.take(items)
                return trash
            } catch is TrashUnavailable {
                continue
            }
        }
        throw Failure.noTrash
    }

    /// Unlike `fileExists`, this counts a dangling symlink as present.
    private func isPresent(_ item: URL) -> Bool {
        var entry = stat()
        return item.withUnsafeFileSystemRepresentation { lstat($0, &entry) } == 0
    }
}

extension Sweeper.Outcome {
    public var summary: String {
        guard left.isEmpty else {
            return "\(counted(left.count)) couldn’t be moved to the Trash."
        }
        return moved == 0 ? "Nothing to move." : "Moved \(counted(moved)) to the Trash."
    }
}

extension Sweeper {
    /// What a dry run reports in place of moving `items`.
    public static func preview(of items: [URL]) -> String {
        items.isEmpty ? "Nothing to move." : "Would move \(counted(items.count)) to the Trash."
    }
}

private func counted(_ items: Int) -> String {
    items == 1 ? "1 item" : "\(items) items"
}
