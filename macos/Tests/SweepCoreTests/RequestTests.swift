import XCTest
@testable import SweepCore

final class RequestTests: XCTestCase {
    private let hour: TimeInterval = 3600

    func testPlainArgumentsAreFolders() throws {
        let request = try Request(arguments: ["/a", "/b"])

        XCTAssertEqual(request.folders.map(\.path), ["/a", "/b"])
        XCTAssertNil(request.olderThan)
        XCTAssertFalse(request.dryRun)
    }

    func testOptionsCanSitAnywhereAmongTheFolders() throws {
        let request = try Request(arguments: ["/a", "--older-than", "30d", "--dry-run", "/b"])

        XCTAssertEqual(request.folders.map(\.path), ["/a", "/b"])
        XCTAssertEqual(request.olderThan, 30 * 24 * hour)
        XCTAssertTrue(request.dryRun)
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
}
