import Foundation
import SweepCore

/// `Sweep [--older-than 30d] [--keep-newest 5] [--dry-run] <folder>...` and
/// `Sweep --duplicates [--dry-run] <file or folder>...` from a shell.
enum Terminal {
    static func run(_ arguments: [String]) -> Int32 {
        do {
            let request = try Request(arguments: arguments)
            return try request.duplicates ? duplicates(request) : contents(request)
        } catch {
            FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
            return EXIT_FAILURE
        }
    }

    private static func contents(_ request: Request) throws -> Int32 {
        let sweeper = Sweeper()
        let items = try sweeper.contents(of: request.paths, filter: request.filter)
        if request.dryRun {
            return show(items, Sweeper.preview(of: items))
        }
        return report(try sweeper.move(items))
    }

    private static func duplicates(_ request: Request) throws -> Int32 {
        let sweeper = Sweeper()
        let found = try sweeper.duplicates(in: request.paths)
        if request.dryRun {
            return show(found.map(\.url), Sweeper.preview(of: found))
        }
        return report(try sweeper.move(found.map(\.url)))
    }

    private static func show(_ items: [URL], _ summary: String) -> Int32 {
        items.forEach { print($0.path) }
        print(summary)
        return EXIT_SUCCESS
    }

    private static func report(_ outcome: Sweeper.Outcome) -> Int32 {
        print(outcome.summary)
        if outcome.moved > 0, !outcome.undoable {
            print("Finder wasn’t reachable, so ⌘Z won’t undo this. Use Put Back in the Trash instead.")
        }
        return outcome.left.isEmpty ? EXIT_SUCCESS : EXIT_FAILURE
    }
}
