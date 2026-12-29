import XCTest
@testable import SweepCore

final class RequestTests: XCTestCase {
    private let hour: TimeInterval = 3600

    func testPlainArgumentsAreFolders() throws {
        let request = try Request(arguments: ["/a", "/b"])

        XCTAssertEqual(request.paths.map(\.path), ["/a", "/b"])
        XCTAssertEqual(request.filter, Sweeper.Filter())
        XCTAssertFalse(request.duplicates)
        XCTAssertFalse(request.dryRun)
    }

    func testOptionsCanSitAnywhereAmongTheFolders() throws {
        let request = try Request(arguments: ["/a", "--older-than", "30d", "--dry-run", "--keep-newest", "5", "/b"])

        XCTAssertEqual(request.paths.map(\.path), ["/a", "/b"])
        XCTAssertEqual(request.filter, Sweeper.Filter(olderThan: 30 * 24 * hour, keepNewest: 5))
        XCTAssertTrue(request.dryRun)
    }

    func testDuplicatesTakeFilesAsWellAsFolders() throws {
        let request = try Request(arguments: ["--duplicates", "/a", "/b.txt"])

        XCTAssertTrue(request.duplicates)
        XCTAssertEqual(request.paths.map(\.path), ["/a", "/b.txt"])
    }

    func testDuplicatesTakeNoOtherFilter() {
        for filter in [["--older-than", "7d"], ["--keep-newest", "2"]] {
            XCTAssertThrowsError(try Request(arguments: ["--duplicates"] + filter + ["/a"])) { error in
                XCTAssertEqual(error as? Sweeper.Failure, .mixedOptions)
            }
        }
    }

    func testAgesComeInHoursDaysAndWeeks() {
        XCTAssertEqual(Request.age("12h"), 12 * hour)
        XCTAssertEqual(Request.age("30d"), 30 * 24 * hour)
        XCTAssertEqual(Request.age("2w"), 14 * 24 * hour)
        XCTAssertEqual(Request.age("0d"), 0)
    }

    func testABadAgeIsAnErrorNotAFolder() {
        for age in ["", "d", "30", "30m", "-3d", "é"] {
            XCTAssertThrowsError(try Request(arguments: ["/a", "--older-than", age]), age) { error in
                XCTAssertEqual(error as? Sweeper.Failure, .badAge(age))
            }
        }
        XCTAssertThrowsError(try Request(arguments: ["--older-than"]))
    }

    func testABadCountIsAnErrorNotAFolder() {
        for count in ["", "few", "-1", "2.5"] {
            XCTAssertThrowsError(try Request(arguments: ["/a", "--keep-newest", count]), count) { error in
                XCTAssertEqual(error as? Sweeper.Failure, .badCount(count))
            }
        }
        XCTAssertThrowsError(try Request(arguments: ["--keep-newest"]))
    }
}
