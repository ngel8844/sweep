import XCTest
@testable import SweepCore

final class SweeperTests: XCTestCase {
    private let files = FileManager.default
    private let day: TimeInterval = 24 * 3600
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
        try backdate(["old.zip", "ancient"], in: folder, by: 30 * day)

        let outcome = try sweeper().sweep([folder], filter: Sweeper.Filter(olderThan: 7 * day))

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(try names(in: folder), ["new.zip"])
    }

    func testTheNewestItemsCanBeLeftBehind() throws {
        let folder = try makeFolder("backups", holding: ["mon.bak", "tue.bak", "wed.bak", "thu.bak"])
        try backdate(["wed.bak"], in: folder, by: 1 * day)
        try backdate(["tue.bak"], in: folder, by: 2 * day)
        try backdate(["mon.bak"], in: folder, by: 3 * day)

        let outcome = try sweeper().sweep([folder], filter: Sweeper.Filter(keepNewest: 2))

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(try names(in: folder), ["thu.bak", "wed.bak"])
    }

    func testKeepingTheNewestAndAnAgeWorkTogether() throws {
        let folder = try makeFolder("backups", holding: ["ancient.bak", "old.bak", "new.bak"])
        try backdate(["old.bak"], in: folder, by: 30 * day)
        try backdate(["ancient.bak"], in: folder, by: 60 * day)

        let outcome = try sweeper().sweep([folder], filter: Sweeper.Filter(olderThan: 7 * day, keepNewest: 2))

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(try names(in: folder), ["new.bak", "old.bak"])
    }

    func testAKeepListHoldsOnToWhatItNames() throws {
        let folder = try makeFolder("downloads", holding: ["notes.txt", "scan.PDF", "setup.dmg", "taxes/2026.csv"])
        let list = "# always here\nnotes.txt\n\n  *.pdf  \ntaxes/\n"
        try Data(list.utf8).write(to: folder.appendingPathComponent(".sweepkeep"))

        let outcome = try sweeper().sweep([folder])

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(try names(in: folder), [".sweepkeep", "notes.txt", "scan.PDF", "taxes"])
    }

    func testKeptItemsDoNotCountAsTheNewest() throws {
        let folder = try makeFolder("logs", holding: ["pinned.txt", "old.log", "new.log"])
        try backdate(["old.log"], in: folder, by: 1 * day)
        try Data("pinned.txt".utf8).write(to: folder.appendingPathComponent(".sweepkeep"))

        let outcome = try sweeper().sweep([folder], filter: Sweeper.Filter(keepNewest: 1))

        XCTAssertEqual(outcome.moved, 1)
        XCTAssertEqual(try names(in: folder), [".sweepkeep", "new.log", "pinned.txt"])
    }

    func testAPreviewCountsAndMeasuresWithoutMoving() throws {
        let folder = try makeFolder("inbox", holding: ["a.txt", "nested/b.txt"])
        for name in ["a.txt", "nested/b.txt"] {
            try Data(count: 1500).write(to: folder.appendingPathComponent(name))
        }

        let items = try sweeper().contents(of: [folder])

        XCTAssertEqual(Sweeper.preview(of: items), "Would move 2 items (3 KB) to the Trash.")
        XCTAssertEqual(Sweeper.preview(of: [URL]()), "Nothing to move.")
        XCTAssertEqual(try names(in: folder), ["a.txt", "nested"])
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

    private func backdate(_ names: [String], in folder: URL, by age: TimeInterval) throws {
        for name in names {
            let path = folder.appendingPathComponent(name).path
            try files.setAttributes([.modificationDate: Date().addingTimeInterval(-age)], ofItemAtPath: path)
        }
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
