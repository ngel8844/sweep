import Foundation

/// What a folder's keep list says should always stay in it.
///
/// The list is a plain text file in the folder with one name per line.
/// `*` and `?` stand in for any characters, so `*.pdf` keeps every PDF.
/// Blank lines and lines starting with `#` are ignored.
struct Keep {
    static let fileName = ".sweepkeep"

    private static let padding = CharacterSet.whitespaces.union(CharacterSet(charactersIn: "\u{FEFF}"))
    private let names: [String]

    /// Reads the keep list of `folder`. Most folders don't have one.
    init(of folder: URL) {
        let list = try? String(contentsOf: folder.appendingPathComponent(Self.fileName), encoding: .utf8)
        names = (list ?? "")
            .split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: Self.padding) }
            .map { $0.hasSuffix("/") ? String($0.dropLast()) : $0 }
            .filter { !$0.isEmpty && !$0.hasPrefix("#") }
            .map(\.precomposedStringWithCanonicalMapping)
    }

    func holds(_ name: String) -> Bool {
        guard !names.isEmpty else {
            return false
        }
        // File names can arrive with accents split from their letters.
        let name = name.precomposedStringWithCanonicalMapping
        return names.contains { fnmatch($0, name, FNM_CASEFOLD) == 0 }
    }
}
