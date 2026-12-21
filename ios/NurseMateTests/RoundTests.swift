import XCTest
@testable import NurseMate

final class RoundTests: XCTestCase {
    private let one = UUID()
    private let two = UUID()
    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Paris") ?? .gmt
        return calendar
    }

    private func care(_ patient: UUID, _ start: String, _ end: String, status: String = "planned") throws -> Care {
        let json = """
        {"id":"\(UUID())","version":1,"treatment_id":"\(UUID())","nurse_id":"\(UUID())",
         "starts_at":"\(start)","ends_at":"\(end)","status":"\(status)",
         "done_at":null,"note":null,"treatment_type":"injection","action":"Soin (démo)",
         "patient":{"id":"\(patient)","first_name":"Patient","last_name":"Démo",
                    "street":"1 rue de la Démo","postal_code":"75000","city":"Ville-Démo","country":"France"}}
        """
        return try APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com"))).decode(Data(json.utf8))
    }

    private var day: Date { Date(timeIntervalSince1970: 1_798_444_800) } // 2026-12-28 09:00 Paris

    func testStopsFollowStartTimesAndJoinBackToBackCares() throws {
        let cares = [
            try care(two, "2026-12-28T09:00:00Z", "2026-12-28T09:30:00Z"),
            try care(one, "2026-12-28T07:00:00Z", "2026-12-28T07:15:00Z"),
            try care(one, "2026-12-28T07:15:00Z", "2026-12-28T07:30:00Z"),
            try care(one, "2026-12-28T18:00:00Z", "2026-12-28T18:15:00Z"),
            try care(two, "2026-12-28T10:00:00Z", "2026-12-28T10:15:00Z", status: "cancelled"),
            try care(two, "2026-12-29T07:00:00Z", "2026-12-29T07:15:00Z")
        ]
        let round = Round(cares: cares, on: day, calendar: calendar)
        XCTAssertEqual(round.stops.map(\.patient.id), [one, two, one])
        XCTAssertEqual(round.stops[0].cares.count, 2)
    }

    func testCaresHoursApartAtOneHomeAreSeparateStops() throws {
        let cares = [
            try care(one, "2026-12-28T07:00:00Z", "2026-12-28T07:15:00Z"),
            try care(one, "2026-12-28T18:00:00Z", "2026-12-28T18:15:00Z")
        ]
        XCTAssertEqual(Round(cares: cares, on: day, calendar: calendar).stops.count, 2)
    }

    func testTheNextStopIsTheFirstWithCareLeft() throws {
        let cares = [
            try care(one, "2026-12-28T07:00:00Z", "2026-12-28T07:15:00Z", status: "done"),
            try care(two, "2026-12-28T09:00:00Z", "2026-12-28T09:30:00Z")
        ]
        let round = Round(cares: cares, on: day, calendar: calendar)
        XCTAssertTrue(round.stops[0].isDone)
        let morning = Date(timeIntervalSince1970: 1_798_444_800 - 3_600) // 07:00 UTC
        XCTAssertEqual(round.next(at: morning)?.patient.id, two)
        let evening = Date(timeIntervalSince1970: 1_798_444_800 + 8 * 3_600)
        XCTAssertNil(round.next(at: evening), "no stop is next once the day's visits are over")
    }

    func testDirectionsOpenMapsWithTheAddress() throws {
        let visit = try care(one, "2026-12-28T07:00:00Z", "2026-12-28T07:15:00Z")
        let round = Round(cares: [visit], on: day, calendar: calendar)
        let url = try XCTUnwrap(round.stops.first?.directionsURL)
        XCTAssertEqual(url.scheme, "maps")
        XCTAssertTrue(url.absoluteString.contains("daddr=1%20rue%20de%20la%20D%C3%A9mo"))
    }
}
