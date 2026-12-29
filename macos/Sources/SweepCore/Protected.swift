import Foundation

/// The places Sweep refuses to touch.
public struct Protected {
    private let landmarks: [URL]
    private let sealed: [URL]

    /// `landmarks` must survive, so they and everything above them are off
    /// limits. `sealed` folders are off limits all the way down.
    public init(landmarks: [URL] = [], sealed: [URL] = []) {
        self.landmarks = landmarks.map(\.canonical)
        self.sealed = sealed.map(\.canonical)
    }

    public static let system: Protected = {
        let home = FileManager.default.homeDirectoryForCurrentUser
        let roots = ["/Applications", "/Library", "/System", "/Users", "/Volumes", "/bin", "/etc", "/opt", "/sbin", "/usr", "/var"]
        return Protected(
            landmarks: roots.map { URL(fileURLWithPath: $0) } + [home, home.appendingPathComponent("Library")],
            sealed: [URL(fileURLWithPath: "/System")]
        )
    }()

    public func covers(_ folder: URL) -> Bool {
        let folder = folder.canonical
        return folder.isVolume
            || landmarks.contains { $0.isWithin(folder) }
            || sealed.contains { folder.isWithin($0) }
    }
}

extension URL {
    var canonical: URL {
        standardizedFileURL.resolvingSymlinksInPath()
    }

    /// True for the folder itself as well as anything beneath it.
    func isWithin(_ folder: URL) -> Bool {
        pathComponents.starts(with: folder.pathComponents)
    }

    var isFolder: Bool {
        (try? resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory ?? false
    }

    var isSymbolicLink: Bool {
        (try? resourceValues(forKeys: [.isSymbolicLinkKey]))?.isSymbolicLink ?? false
    }

    /// An item whose date can't be read counts as brand new, so it is never swept as old.
    var lastModified: Date {
        (try? resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantFuture
    }

    var isVolume: Bool {
        (try? resourceValues(forKeys: [.isVolumeKey]))?.isVolume ?? false
    }

    /// The bytes in a file, or in everything inside a folder. A link counts
    /// as itself, not as what it points to.
    var size: Int {
        guard isFolder else {
            return fileSize
        }
        let inside = FileManager.default.enumerator(at: self, includingPropertiesForKeys: [.fileSizeKey])
        return inside?.reduce(0) { $0 + (($1 as? URL)?.fileSize ?? 0) } ?? 0
    }

    private var fileSize: Int {
        (try? resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
    }
}
