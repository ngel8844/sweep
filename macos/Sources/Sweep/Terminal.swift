import Foundation
import SweepCore

/// `Sweep [--older-than 30d] [--dry-run] <folder>...` from a shell.
enum Terminal {
    static func run(_ arguments: [String]) -> Int32 {
        do {
            let request = try Request(arguments: arguments)
            return try request.dryRun ? preview(request) : sweep(request)
        } catch {
            FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
            return EXIT_FAILURE
        }
    }

    private static func preview(_ request: Request) throws -> Int32 {
        let items = try Sweeper().contents(of: request.folders, olderThan: request.olderThan)
        items.forEach { print($0.path) }
        print(Sweeper.preview(of: items))
        return EXIT_SUCCESS
    }

    private static func sweep(_ request: Request) throws -> Int32 {
        let outcome = try Sweeper().sweep(request.folders, olderThan: request.olderThan)
        print(outcome.summary)
        if outcome.moved > 0, !outcome.undoable {
            print("Finder wasn’t reachable, so ⌘Z won’t undo this. Use Put Back in the Trash instead.")
        }
        return outcome.left.isEmpty ? EXIT_SUCCESS : EXIT_FAILURE
    }
}
