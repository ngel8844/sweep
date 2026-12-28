import Foundation
import SweepCore

/// `Sweep <folder>...` from a shell.
enum Terminal {
    static func sweep(_ folders: [URL]) -> Int32 {
        do {
            let outcome = try Sweeper().sweep(folders)
            print(outcome.summary)
            if outcome.moved > 0, !outcome.undoable {
                print("Finder wasn’t reachable, so ⌘Z won’t undo this. Use Put Back in the Trash instead.")
            }
            return outcome.left.isEmpty ? EXIT_SUCCESS : EXIT_FAILURE
        } catch {
            FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
            return EXIT_FAILURE
        }
    }
}
