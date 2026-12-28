import Foundation

/// A sweep asked for on the command line.
public struct Request: Equatable {
    public var folders: [URL] = []
    /// Only take items last modified at least this long ago.
    public var olderThan: TimeInterval?
    /// Show what would be moved without moving it.
    public var dryRun = false

    public init(arguments: [String]) throws {
        var arguments = arguments[...]
        while let argument = arguments.popFirst() {
            switch argument {
            case "--dry-run":
                dryRun = true
            case "--older-than":
                let text = arguments.popFirst() ?? ""
                guard let age = Self.age(text) else {
                    throw Sweeper.Failure.badAge(text)
                }
                olderThan = age
            default:
                folders.append(URL(fileURLWithPath: argument))
            }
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
