import XCTest
@testable import SweepCore

final class ProtectedTests: XCTestCase {
    private let home = FileManager.default.homeDirectoryForCurrentUser

    func testSystemFoldersAreProtected() {
        for path in ["/", "/System", "/System/Library", "/Applications", "/Library", "/Users", "/Volumes", "/opt", "/usr"] {
            XCTAssertTrue(Protected.system.covers(URL(fileURLWithPath: path)), path)
        }
    }

    func testTheHomeFolderAndItsLibraryAreProtected() {
        XCTAssertTrue(Protected.system.covers(home))
        XCTAssertTrue(Protected.system.covers(home.appendingPathComponent("Library")))
    }

    func testOrdinaryFoldersAreNot() {
        XCTAssertFalse(Protected.system.covers(home.appendingPathComponent("Downloads")))
        XCTAssertFalse(Protected.system.covers(home.appendingPathComponent("Library/Caches")))
        XCTAssertFalse(Protected.system.covers(FileManager.default.temporaryDirectory))
    }

    func testLandmarksProtectThemselvesAndTheirParentsOnly() {
        let protected = Protected(landmarks: [URL(fileURLWithPath: "/a/b")])

        XCTAssertTrue(protected.covers(URL(fileURLWithPath: "/a")))
        XCTAssertTrue(protected.covers(URL(fileURLWithPath: "/a/b")))
        XCTAssertFalse(protected.covers(URL(fileURLWithPath: "/a/b/c")))
        XCTAssertFalse(protected.covers(URL(fileURLWithPath: "/a/bc")))
    }

    func testSealedFoldersAreProtectedAllTheWayDown() {
        let protected = Protected(sealed: [URL(fileURLWithPath: "/a/b")])

        XCTAssertTrue(protected.covers(URL(fileURLWithPath: "/a/b")))
        XCTAssertTrue(protected.covers(URL(fileURLWithPath: "/a/b/c/d")))
        XCTAssertFalse(protected.covers(URL(fileURLWithPath: "/a")))
    }
}
