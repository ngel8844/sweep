import Foundation

/// Empties folders into the Trash and leaves the folders in place.
public struct Sweeper {
    public struct Outcome: Equatable {
        public let moved: Int
        public let left: [URL]
        public let undoable: Bool
    }

    /// Narrows a sweep down from everything in the folder.
    public struct Filter: Equatable {
        /// Only take items last modified at least this long ago.
        public var olderThan: TimeInterval?
        /// Leave this many of the most recently modified items in each folder.
        public var keepNewest: Int

        public init(olderThan: TimeInterval? = nil, keepNewest: Int = 0) {
            self.olderThan = olderThan
            self.keepNewest = keepNewest
        }
    }

    public enum Failure: LocalizedError, Equatable {
        case protected(URL)
        case noTrash
        case badAge(String)
        case badCount(String)
        case mixedOptions

        public var errorDescription: String? {
            switch self {
            case .protected(let item):
                let name = FileManager.default.displayName(atPath: item.path)
                return "“\(name)” is part of the system. Sweep leaves it alone."
            case .noTrash:
                return "The Trash isn’t available right now."
            case .badAge(let text):
                return "“\(text)” isn’t an age Sweep understands. Use a number and a unit, like 12h, 30d or 2w."
            case .badCount(let text):
                return "“\(text)” isn’t a count Sweep understands. --keep-newest takes a whole number, like 5."
            case .mixedOptions:
                return "--duplicates works on its own. Leave out --older-than and --keep-newest."
            }
        }
    }

    /// Files that belong to the folder rather than to its contents: Finder's
    /// settings for it, its keep list, and the placeholders that keep an
    /// empty folder in git.
    private static let stays: Set<String> = [".DS_Store", ".localized", "Icon\r", Keep.fileName, ".gitkeep", ".keep"]

    /// Read along with the directory listing, so that checking these later
    /// costs nothing per item.
    private static let details: [URLResourceKey] = [.isSymbolicLinkKey, .contentModificationDateKey]

    let protected: Protected
    let files = FileManager.default
    private let trashes: [Trash]

    /// Each trash is tried in turn until one is available.
    public init(protected: Protected = .system, trashes: [Trash] = [FinderTrash(), DirectTrash()]) {
        self.protected = protected
        self.trashes = trashes
    }

    public func sweep(_ selection: [URL], filter: Filter = Filter()) throws -> Outcome {
        try move(contents(of: selection, filter: filter))
    }

    /// Moves exactly `items` to the Trash and reports how that went.
    public func move(_ items: [URL]) throws -> Outcome {
        guard !items.isEmpty else {
            return Outcome(moved: 0, left: [], undoable: true)
        }
        let trash = try hand(items)
        let left = items.filter(isPresent)
        return Outcome(moved: items.count - left.count, left: left, undoable: trash.undoable)
    }

    /// Everything directly inside the selected folders that their keep lists
    /// and `filter` let go. Nothing is listed if any of the folders is
    /// protected.
    public func contents(of selection: [URL], filter: Filter = Filter()) throws -> [URL] {
        let cutoff = filter.olderThan.map { Date().addingTimeInterval(-$0) }
        return try outermost(selection).flatMap { folder -> [URL] in
            guard !protected.covers(folder) else {
                throw Failure.protected(folder)
            }
            let keep = Keep(of: folder)
            var leaving = try files
                .contentsOfDirectory(at: folder, includingPropertiesForKeys: Self.details)
                .filter { !Self.stays.contains($0.lastPathComponent) && !keep.holds($0.lastPathComponent) }
            if filter.keepNewest > 0 {
                leaving = Array(leaving.sorted(by: Self.newerFirst).dropFirst(filter.keepNewest))
            }
            return leaving.filter { item in cutoff.map { item.lastModified < $0 } ?? true }
        }
    }

    /// Names settle a tie, so the same items stay every time.
    private static func newerFirst(_ one: URL, _ other: URL) -> Bool {
        one.lastModified == other.lastModified
            ? one.lastPathComponent < other.lastPathComponent
            : one.lastModified > other.lastModified
    }

    /// The selected folders, without repeats and without folders that sit
    /// inside another selected folder, since the outer one already covers them.
    func outermost(_ selection: [URL]) -> [URL] {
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
            return "\(counted(left.count, "item")) couldn’t be moved to the Trash."
        }
        return moved == 0 ? "Nothing to move." : "Moved \(counted(moved, "item")) to the Trash."
    }
}

extension Sweeper {
    /// What a dry run reports in place of moving `items`.
    public static func preview(of items: [URL]) -> String {
        guard !items.isEmpty else {
            return "Nothing to move."
        }
        let size = items.reduce(0) { $0 + $1.size }
        return "Would move \(counted(items.count, "item")) (\(amount(size))) to the Trash."
    }
}

func counted(_ count: Int, _ noun: String) -> String {
    count == 1 ? "1 \(noun)" : "\(count) \(noun)s"
}

/// A size the way Finder writes it, like “1.2 MB”.
func amount(_ bytes: Int) -> String {
    let formatter = ByteCountFormatter()
    formatter.countStyle = .file
    formatter.allowsNonnumericFormatting = false
    return formatter.string(fromByteCount: Int64(bytes))
}
