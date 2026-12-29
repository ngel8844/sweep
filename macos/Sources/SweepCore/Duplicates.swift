import CryptoKit
import Foundation

/// An extra copy of a file that stays somewhere else in the selection.
public struct Duplicate: Equatable {
    public let url: URL
    public let size: Int
}

extension Sweeper {
    /// Lists the extra copies among the selected files and everything inside
    /// the selected folders. One file of each identical set stays: the one
    /// created first, or between files of the same age, the one with the
    /// shortest name.
    ///
    /// Hidden files and folders, links, empty files, the insides of packages
    /// such as apps, files that only exist in the cloud and anything a keep
    /// list names are never looked at. The search ends early once
    /// `searching` returns false.
    public func duplicates(
        in selection: [URL],
        while searching: @escaping () -> Bool = { true }
    ) throws -> [Duplicate] {
        let block = UnsafeMutableRawBufferPointer.allocate(byteCount: 256 * 1024, alignment: 16)
        defer { block.deallocate() }

        let search = Search(block: block, searching: searching)
        return search.extras(among: try candidates(in: selection, while: searching))
    }

    private func candidates(in selection: [URL], while searching: () -> Bool) throws -> [Candidate] {
        let folders = outermost(selection)
        var seen: Set<URL> = []
        let loose = selection
            .map(\.standardizedFileURL)
            .filter { file in
                let real = file.canonical
                return file.isFile && !folders.contains(where: real.isWithin) && seen.insert(real).inserted
            }

        if let off = (folders + loose).first(where: protected.covers) {
            throw Failure.protected(off)
        }

        var found = loose.compactMap(Candidate.init)
        var pending = folders
        while let folder = pending.popLast(), searching() {
            let keep = Keep(of: folder)
            let items = try? files.contentsOfDirectory(
                at: folder,
                includingPropertiesForKeys: Candidate.details,
                options: .skipsHiddenFiles
            )
            for item in items ?? [] where !keep.holds(item.lastPathComponent) {
                if item.isPlainFolder {
                    pending.append(item)
                } else if let file = Candidate(item) {
                    found.append(file)
                }
            }
        }
        return found
    }
}

private struct Candidate {
    static let details: [URLResourceKey] = [
        .isRegularFileKey, .isDirectoryKey, .isPackageKey,
        .fileSizeKey, .creationDateKey, .ubiquitousItemDownloadingStatusKey,
    ]

    let url: URL
    let size: Int
    let created: Date

    init?(_ url: URL) {
        guard
            let about = try? url.resourceValues(forKeys: Set(Self.details)),
            about.isRegularFile == true,
            about.ubiquitousItemDownloadingStatus != URLUbiquitousItemDownloadingStatus.notDownloaded,
            let size = about.fileSize, size > 0,
            let created = about.creationDate
        else {
            return nil
        }
        self.url = url
        self.size = size
        self.created = created
    }

    /// The copy that sorts first is the one that stays.
    static func staysFirst(_ one: Candidate, _ other: Candidate) -> Bool {
        (one.created, one.url.lastPathComponent.count, one.url.path)
            < (other.created, other.url.lastPathComponent.count, other.url.path)
    }
}

private struct Search {
    /// Files are told apart by this much of their start before any is read whole.
    static let head = 16 * 1024

    /// Set on a file whose contents would have to be downloaded first.
    static let dataless: UInt32 = 0x4000_0000

    let block: UnsafeMutableRawBufferPointer
    let searching: () -> Bool

    func extras(among files: [Candidate]) -> [Duplicate] {
        var extras: [Duplicate] = []
        for sized in alike(files, by: { $0.size }) {
            for started in alike(sized, by: { digest(of: $0.url, upTo: Self.head) }) {
                let identical = started[0].size <= Self.head
                    ? [started]
                    : alike(started, by: { digest(of: $0.url, upTo: .max) })
                extras += identical.flatMap(spares)
            }
        }
        return extras.sorted { $0.url.path < $1.url.path }
    }

    /// Sorts `files` into the sets that share a key. A file whose key is one
    /// of a kind, or can't be worked out, is dropped.
    private func alike<Key: Hashable>(_ files: [Candidate], by key: (Candidate) -> Key?) -> [[Candidate]] {
        var sets: [Key: [Candidate]] = [:]
        for file in files {
            if let key = key(file) {
                sets[key, default: []].append(file)
            }
        }
        return sets.values.filter { $0.count > 1 }
    }

    /// Everything in a set of identical files except the one that stays.
    private func spares(_ copies: [Candidate]) -> [Duplicate] {
        // Two names for one file on disk are not copies of each other.
        var seen: Set<Identity> = []
        return copies
            .sorted(by: Candidate.staysFirst)
            .filter { copy in Identity(of: copy.url).map { seen.insert($0).inserted } ?? false }
            .dropFirst()
            .map { Duplicate(url: $0.url, size: $0.size) }
    }

    /// The SHA-256 of the first `limit` bytes of a file. Nothing if the file
    /// can't be read, isn't stored on this Mac, or the search was stopped.
    private func digest(of file: URL, upTo limit: Int) -> SHA256.Digest? {
        let descriptor = open(file.path, O_RDONLY | O_NOFOLLOW)
        guard descriptor >= 0 else {
            return nil
        }
        defer { close(descriptor) }

        var about = stat()
        guard fstat(descriptor, &about) == 0, about.st_flags & Self.dataless == 0 else {
            return nil
        }

        var hash = SHA256()
        var left = limit
        while left > 0 {
            guard searching() else {
                return nil
            }
            let count = read(descriptor, block.baseAddress, min(block.count, left))
            if count == 0 {
                break
            }
            guard count > 0 else {
                if errno == EINTR { continue }
                return nil
            }
            hash.update(bufferPointer: UnsafeRawBufferPointer(rebasing: block[..<count]))
            left -= count
        }
        return hash.finalize()
    }
}

/// The volume a file is on and its number there.
private struct Identity: Hashable {
    let volume: dev_t
    let file: ino_t

    init?(of url: URL) {
        var entry = stat()
        guard url.withUnsafeFileSystemRepresentation({ lstat($0, &entry) }) == 0 else {
            return nil
        }
        volume = entry.st_dev
        file = entry.st_ino
    }
}

extension Sweeper {
    /// What a dry run reports in place of moving `duplicates`.
    public static func preview(of duplicates: [Duplicate]) -> String {
        guard !duplicates.isEmpty else {
            return "No duplicates found."
        }
        return "Would move \(counted(duplicates.count, "duplicate")) (\(size(of: duplicates))) to the Trash."
    }

    /// What to ask before moving `duplicates`: the question, and under it
    /// how much they hold and the first few of their names.
    public static func question(about duplicates: [Duplicate]) -> (title: String, detail: String) {
        let shown = 12
        var lines = duplicates.prefix(shown).map(\.url.nearby)
        if duplicates.count > shown {
            lines.append("and \(duplicates.count - shown) more")
        }
        return (
            "Move \(counted(duplicates.count, "duplicate")) to the Trash?",
            "One copy of each file stays. The rest take up \(size(of: duplicates)).\n\n"
                + lines.joined(separator: "\n")
        )
    }

    private static func size(of duplicates: [Duplicate]) -> String {
        amount(duplicates.reduce(0) { $0 + $1.size })
    }
}

extension URL {
    fileprivate var isFile: Bool {
        (try? resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile ?? false
    }

    /// A real folder to look inside: not a link to one, and not a package
    /// like an app or a photo library, which only looks like a file.
    fileprivate var isPlainFolder: Bool {
        let about = try? resourceValues(forKeys: [.isDirectoryKey, .isPackageKey])
        return about?.isDirectory == true && about?.isPackage != true
    }

    /// A file's name with the folder it sits in, enough to tell copies apart.
    fileprivate var nearby: String {
        deletingLastPathComponent().lastPathComponent + "/" + lastPathComponent
    }
}
