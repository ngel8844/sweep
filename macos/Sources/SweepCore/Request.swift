import Foundation

/// A sweep asked for on the command line.
public struct Request: Equatable {
    public var paths: [URL] = []
    /// Take the extra copies of identical files instead of everything.
    public var duplicates = false
    public var filter = Sweeper.Filter()
    /// Show what would be moved without moving it.
    public var dryRun = false

    public init(arguments: [String]) throws {
        var arguments = arguments[...]
        while let argument = arguments.popFirst() {
            switch argument {
            case "--dry-run":
                dryRun = true
            case "--duplicates":
                duplicates = true
            case "--older-than":
                let text = arguments.popFirst() ?? ""
                guard let age = Self.age(text) else {
                    throw Sweeper.Failure.badAge(text)
                }
                filter.olderThan = age
            case "--keep-newest":
                let text = arguments.popFirst() ?? ""
                guard let count = Int(text), count >= 0 else {
                    throw Sweeper.Failure.badCount(text)
                }
                filter.keepNewest = count
            default:
                paths.append(URL(fileURLWithPath: argument))
            }
        }
        if duplicates, filter != Sweeper.Filter() {
            throw Sweeper.Failure.mixedOptions
        }
    }

    /// Reads ages like `12h`, `30d` and `2w`.
    static func age(_ text: String) -> TimeInterval? {
        let hours: [Character: Double] = ["h": 1, "d": 24, "w": 24 * 7]
        guard let unit = text.last.flatMap({ hours[$0] }), let count = UInt(text.dropLast()) else {
            return nil
        }
        return Double(count) * unit * 3600
    }
}
