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

        public var errorDescription: String? {
            switch self {
            case .protected(let folder):
                let name = FileManager.default.displayName(atPath: folder.path)
                return "“\(name)” is a system folder. Sweep leaves those alone."
            case .noTrash:
                return "The Trash isn’t available right now."
            }
        }
    }

    /// Finder's own bookkeeping for the folder, which isn't part of its contents.
    private static let stays: Set<String> = [".DS_Store", ".localized", "Icon\r"]

    private let protected: Protected
    private let trashes: [Trash]
    private let files = FileManager.default

    /// Each trash is tried in turn until one is available.
    public init(protected: Protected = .system, trashes: [Trash] = [FinderTrash(), DirectTrash()]) {
        self.protected = protected
        self.trashes = trashes
    }

    public func sweep(_ selection: [URL]) throws -> Outcome {
        let items = try contents(of: selection)
        guard !items.isEmpty else {
            return Outcome(moved: 0, left: [], undoable: true)
        }
        let trash = try hand(items)
        let left = items.filter(isPresent)
        return Outcome(moved: items.count - left.count, left: left, undoable: trash.undoable)
    }

    /// Everything directly inside the selected folders. Nothing is listed if
    /// any of them is protected.
    public func contents(of selection: [URL]) throws -> [URL] {
        try outermost(selection).flatMap { folder -> [URL] in
            guard !protected.covers(folder) else {
                throw Failure.protected(folder)
            }
            return try files
                .contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
                .filter { !Self.stays.contains($0.lastPathComponent) }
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
        (try? files.attributesOfItem(atPath: item.path)) != nil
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

private func counted(_ items: Int) -> String {
    items == 1 ? "1 item" : "\(items) items"
}
