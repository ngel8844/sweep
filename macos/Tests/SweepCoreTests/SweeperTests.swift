import XCTest
@testable import SweepCore

final class SweeperTests: XCTestCase {
    private let files = FileManager.default
    private var root: URL!

    override func setUpWithError() throws {
        root = files.temporaryDirectory.appendingPathComponent("sweep-\(UUID().uuidString)")
        try files.createDirectory(at: root, withIntermediateDirectories: true)
    }

    override func tearDown() {
        try? files.removeItem(at: root)
    }

    func testEmptiesTheFolderAndKeepsIt() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt", "b.txt", "nested/deep/c.txt"])

        let outcome = try sweeper().sweep([folder])

        XCTAssertEqual(outcome.moved, 3)
        XCTAssertEqual(outcome.left, [])
        XCTAssertEqual(try names(in: folder), [])
        XCTAssertTrue(folder.isFolder)
    }

    func testTakesHiddenFilesButLeavesFolderSettings() throws {
        let folder = try makeFolder("inbox", holding: [".hidden", ".DS_Store", ".localized", "a.txt"])

        let outcome = try sweeper().sweep([folder])

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(try names(in: folder), [".DS_Store", ".localized"])
    }

    func testPlaceholdersThatKeepAFolderInGitStay() throws {
        let folder = try makeFolder("tmp", holding: [".gitkeep", ".keep", "build.log"])

        let outcome = try sweeper().sweep([folder])

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(try names(in: folder), [".gitkeep", ".keep"])
    }

    func testWithAnAgeOnlyOlderItemsAreTaken() throws {
        let folder = try makeFolder("downloads", holding: ["old.zip", "ancient/a.txt", "new.zip"])
        let lastMonth = Date().addingTimeInterval(-30 * 24 * 3600)
        for name in ["old.zip", "ancient"] {
            try files.setAttributes([.modificationDate: lastMonth], ofItemAtPath: folder.appendingPathComponent(name).path)
        }

        let outcome = try sweeper().sweep([folder], olderThan: 7 * 24 * 3600)

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(try names(in: folder), ["new.zip"])
    }

    func testAPreviewCountsWithoutMoving() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt", "b.txt"])

        let items = try sweeper().contents(of: [folder])

        XCTAssertEqual(Sweeper.preview(of: items), "Would move 2 items to the Trash.")
        XCTAssertEqual(Sweeper.preview(of: []), "Nothing to move.")
        XCTAssertEqual(try names(in: folder), ["a.txt", "b.txt"])
    }

    func testAnEmptyFolderIsNothingToMove() throws {
        let folder = try makeFolder("inbox", holding: [])

        let outcome = try sweeper(trashes: []).sweep([folder])

        XCTAssertEqual(outcome.moved, 0)
        XCTAssertEqual(outcome.summary, "Nothing to move.")
    }

    func testAFolderInsideAnotherSelectedFolderIsNotListedTwice() throws {
        let outer = try makeFolder("outer", holding: ["a.txt", "inner/b.txt"])
        let inner = outer.appendingPathComponent("inner")

        let items = try sweeper().contents(of: [inner, outer, outer])

        XCTAssertEqual(items.map(\.lastPathComponent).sorted(), ["a.txt", "inner"])
    }

    func testFilesAndMissingPathsInTheSelectionAreIgnored() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt"])
        let selection = [folder.appendingPathComponent("a.txt"), folder.appendingPathComponent("gone")]

        XCTAssertEqual(try sweeper().contents(of: selection), [])
    }

    func testASymlinkIsMovedWithoutTouchingItsTarget() throws {
        let target = try makeFolder("target", holding: ["precious.txt"])
        let folder = try makeFolder("inbox", holding: [])
        try files.createSymbolicLink(at: folder.appendingPathComponent("link"), withDestinationURL: target)

        let outcome = try sweeper().sweep([folder])

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(try names(in: target), ["precious.txt"])
    }

    func testAProtectedFolderStopsTheWholeSweep() throws {
        let safe = try makeFolder("safe", holding: ["a.txt"])
        let precious = try makeFolder("precious", holding: ["b.txt"])
        let sweeper = sweeper(protected: Protected(landmarks: [precious]))

        XCTAssertThrowsError(try sweeper.sweep([safe, precious])) { error in
            XCTAssertEqual(error as? Sweeper.Failure, .protected(precious.canonical))
        }
        XCTAssertEqual(try names(in: safe), ["a.txt"])
    }

    func testASymlinkToAProtectedFolderIsProtectedToo() throws {
        let precious = try makeFolder("precious", holding: ["b.txt"])
        let shortcut = root.appendingPathComponent("shortcut")
        try files.createSymbolicLink(at: shortcut, withDestinationURL: precious)
        let sweeper = sweeper(protected: Protected(landmarks: [precious]))

        XCTAssertThrowsError(try sweeper.sweep([shortcut]))
        XCTAssertEqual(try names(in: precious), ["b.txt"])
    }

    func testFallsBackWhenTheFirstTrashIsUnavailable() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt"])

        let outcome = try sweeper(trashes: [Unavailable(), Shredder(undoable: false)]).sweep([folder])

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertFalse(outcome.undoable)
    }

    func testFailsWhenNoTrashIsAvailable() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt"])

        XCTAssertThrowsError(try sweeper(trashes: [Unavailable()]).sweep([folder])) { error in
            XCTAssertEqual(error as? Sweeper.Failure, .noTrash)
        }
    }

    func testReportsWhatCouldNotBeMoved() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt", "stuck.txt"])

        let outcome = try sweeper(trashes: [Shredder(skipping: "stuck.txt")]).sweep([folder])

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(outcome.left.map(\.lastPathComponent), ["stuck.txt"])
        XCTAssertEqual(outcome.summary, "1 item couldn’t be moved to the Trash.")
    }

    func testTheRealTrashTakesItems() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt", "nested/b.txt"])

        let outcome = try sweeper(trashes: [DirectTrash()]).sweep([folder])

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(outcome.summary, "Moved 2 items to the Trash.")
        XCTAssertEqual(try names(in: folder), [])
    }

    private func sweeper(protected: Protected = Protected(), trashes: [Trash] = [Shredder()]) -> Sweeper {
        Sweeper(protected: protected, trashes: trashes)
    }

    private func makeFolder(_ name: String, holding paths: [String]) throws -> URL {
        let folder = root.appendingPathComponent(name)
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        for path in paths {
            let file = folder.appendingPathComponent(path)
            try files.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data().write(to: file)
        }
        return folder
    }

    private func names(in folder: URL) throws -> [String] {
        try files.contentsOfDirectory(atPath: folder.path).sorted()
    }
}

/// Stands in for the Trash by deleting outright, so tests leave nothing behind.
private struct Shredder: Trash {
    var undoable = true
    var skipping: String?

    func take(_ items: [URL]) {
        for item in items where item.lastPathComponent != skipping {
            try? FileManager.default.removeItem(at: item)
        }
    }
}

private struct Unavailable: Trash {
    let undoable = true

    func take(_ items: [URL]) throws {
        throw TrashUnavailable()
    }
}
