import XCTest
@testable import SweepCore

final class DuplicatesTests: XCTestCase {
    private let files = FileManager.default
    private let first = Date().addingTimeInterval(-3600)
    private let minute: TimeInterval = 60
    private var root: URL!

    override func setUpWithError() throws {
        root = files.temporaryDirectory.appendingPathComponent("sweep-\(UUID().uuidString)")
        try files.createDirectory(at: root, withIntermediateDirectories: true)
    }

    override func tearDown() {
        try? files.removeItem(at: root)
    }

    func testTheCopyMadeFirstStays() throws {
        try write("report.pdf", "same", created: first)
        try write("copies/second.pdf", "same", created: first + minute)
        try write("later/third.pdf", "same", created: first + 2 * minute)
        try write("other.pdf", "different", created: first)

        XCTAssertEqual(try extras(in: [root]), ["second.pdf", "third.pdf"])
    }

    func testBetweenCopiesOfOneAgeTheShortestNameStays() throws {
        try write("photo 2.jpg", "same", created: first)
        try write("photo.jpg", "same", created: first)
        try write("photo copy.jpg", "same", created: first)

        XCTAssertEqual(try extras(in: [root]), ["photo 2.jpg", "photo copy.jpg"])
    }

    func testEverySetOfCopiesKeepsOne() throws {
        try write("a.txt", "letters", created: first)
        try write("a2.txt", "letters", created: first + minute)
        try write("b.txt", "numbers", created: first)
        try write("b2.txt", "numbers", created: first + minute)

        XCTAssertEqual(try extras(in: [root]), ["a2.txt", "b2.txt"])
    }

    func testTheSameSizeIsNotTheSameFile() throws {
        try write("a.txt", "abcd", created: first)
        try write("b.txt", "abce", created: first)

        XCTAssertEqual(try extras(in: [root]), [])
    }

    func testLargeFilesAreComparedToTheLastByte() throws {
        let film = Data(repeating: 7, count: 300_000)
        var recut = film
        recut[recut.count - 1] = 8
        try write("film.mov", film, created: first)
        try write("film copy.mov", film, created: first + minute)
        try write("recut.mov", recut, created: first + minute)

        XCTAssertEqual(try extras(in: [root]), ["film copy.mov"])
    }

    func testEmptyFilesAreNotCopiesOfEachOther() throws {
        try write("a.txt", "", created: first)
        try write("b.txt", "", created: first)

        XCTAssertEqual(try extras(in: [root]), [])
    }

    func testHiddenFilesAndFoldersAreLeftAlone() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        try write(".env", "same", created: first + minute)
        try write(".git/objects/a", "same", created: first + minute)

        XCTAssertEqual(try extras(in: [root]), ["b.txt"])
    }

    func testTheInsidesOfAnAppAreLeftAlone() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        try write("Tool.app/Contents/Resources/c.txt", "same", created: first + minute)

        XCTAssertEqual(try extras(in: [root]), ["b.txt"])
    }

    func testLinksAreNotFollowed() throws {
        try write("real/a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        let real = root.appendingPathComponent("real")
        try files.createSymbolicLink(at: root.appendingPathComponent("folder link"), withDestinationURL: real)
        try files.createSymbolicLink(
            at: root.appendingPathComponent("file link.txt"),
            withDestinationURL: real.appendingPathComponent("a.txt")
        )

        XCTAssertEqual(try extras(in: [root]), ["b.txt"])
    }

    func testTwoNamesForOneFileAreNotCopies() throws {
        try write("a.txt", "same", created: first)
        try files.linkItem(at: root.appendingPathComponent("a.txt"), to: root.appendingPathComponent("b.txt"))
        try write("c.txt", "same", created: first + minute)

        XCTAssertEqual(try extras(in: [root]), ["c.txt"])
    }

    func testFilesCanBeSelectedWithoutTheirFolder() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        try write("c.txt", "same", created: first + 2 * minute)

        XCTAssertEqual(try extras(in: [at("a.txt"), at("b.txt")]), ["b.txt"])
    }

    func testFilesAndFoldersCanBeSelectedTogether() throws {
        try write("loose.txt", "same", created: first)
        try write("folder/inside.txt", "same", created: first + minute)
        try write("left out.txt", "same", created: first + minute)

        XCTAssertEqual(try extras(in: [at("loose.txt"), at("folder")]), ["inside.txt"])
    }

    func testAFileSelectedTwiceIsNotItsOwnCopy() throws {
        try write("a.txt", "only one", created: first)
        try write("inner/b.txt", "another", created: first)

        let selection = [at("a.txt"), root!, at("a.txt"), at("inner"), at("inner/b.txt")]

        XCTAssertEqual(try extras(in: selection), [])
    }

    func testAKeepListTakesItsFilesOutOfTheSearch() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        try write("inner/c.txt", "same", created: first + minute)
        try write("inner/.sweepkeep", "c.txt", created: first)

        XCTAssertEqual(try extras(in: [root]), ["b.txt"])
    }

    func testAProtectedFolderStopsTheSearch() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first)
        let sweeper = Sweeper(protected: Protected(landmarks: [root]), trashes: [])

        XCTAssertThrowsError(try sweeper.duplicates(in: [root])) { error in
            XCTAssertEqual(error as? Sweeper.Failure, .protected(root.canonical))
        }
    }

    func testAFileInASealedFolderStopsTheSearch() throws {
        try write("system/a.dylib", "same", created: first)
        try write("b.dylib", "same", created: first)
        let sweeper = Sweeper(protected: Protected(sealed: [at("system")]), trashes: [])

        XCTAssertThrowsError(try sweeper.duplicates(in: [at("system/a.dylib"), at("b.dylib")]))
    }

    func testAStoppedSearchFindsNothing() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first)

        let found = try Sweeper(protected: Protected(), trashes: []).duplicates(in: [root], while: { false })

        XCTAssertEqual(found, [])
    }

    func testMovingTheExtrasLeavesOneOfEach() throws {
        try write("a.txt", "same", created: first)
        try write("b.txt", "same", created: first + minute)
        try write("nested/c.txt", "same", created: first + minute)
        try write("d.txt", "different", created: first)
        let sweeper = Sweeper(protected: Protected(), trashes: [DirectTrash()])

        let outcome = try sweeper.move(sweeper.duplicates(in: [root]).map(\.url))

        XCTAssertEqual(outcome.moved, 2)
        XCTAssertEqual(try files.contentsOfDirectory(atPath: root.path).sorted(), ["a.txt", "d.txt", "nested"])
        XCTAssertEqual(try files.contentsOfDirectory(atPath: at("nested").path), [])
    }

    func testThePreviewAndTheQuestionSayHowMuch() throws {
        let found = (1...14).map { Duplicate(url: at("album/photo \($0).jpg"), size: 250_000) }

        let question = Sweeper.question(about: found)

        XCTAssertEqual(Sweeper.preview(of: found), "Would move 14 duplicates (3.5 MB) to the Trash.")
        XCTAssertEqual(Sweeper.preview(of: [Duplicate]()), "No duplicates found.")
        XCTAssertEqual(question.title, "Move 14 duplicates to the Trash?")
        XCTAssertTrue(question.detail.hasPrefix("One copy of each file stays. The rest take up 3.5 MB.\n\nalbum/photo 1.jpg\n"))
        XCTAssertTrue(question.detail.hasSuffix("album/photo 12.jpg\nand 2 more"))
    }

    private func at(_ path: String) -> URL {
        root.appendingPathComponent(path)
    }

    private func write(_ path: String, _ contents: String, created: Date) throws {
        try write(path, Data(contents.utf8), created: created)
    }

    private func write(_ path: String, _ contents: Data, created: Date) throws {
        let file = at(path)
        try files.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try contents.write(to: file)
        try files.setAttributes([.creationDate: created, .modificationDate: created], ofItemAtPath: file.path)
    }

    /// The names of the extra copies in `selection`.
    private func extras(in selection: [URL]) throws -> [String] {
        let sweeper = Sweeper(protected: Protected(), trashes: [])
        return try sweeper.duplicates(in: selection).map(\.url.lastPathComponent).sorted()
    }
}
