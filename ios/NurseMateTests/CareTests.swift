import XCTest
@testable import NurseMate

final class CareTests: XCTestCase {
    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Paris") ?? .current
        return calendar
    }

    private func date(_ day: Int, _ hour: Int, _ minute: Int = 0) throws -> Date {
        try XCTUnwrap(calendar.date(from: DateComponents(year: 2027, month: 1, day: day, hour: hour, minute: minute)))
    }

    private func care(from start: Date, to end: Date) throws -> Care {
        let json = """
        {"id": "\(UUID())", "version": 1, "treatment_id": "\(UUID())", "nurse_id": "\(UUID())",
         "starts_at": "\(start.formatted(.iso8601))", "ends_at": "\(end.formatted(.iso8601))",
         "status": "planned", "done_at": null, "note": null, "treatment_type": "medication",
         "action": "Perfusion (démo)",
         "patient": {"id": "\(UUID())", "first_name": "Patient", "last_name": "Fictif",
                     "street": "1 rue de l'Exemple", "postal_code": "00000", "city": "Ville-Démo",
                     "country": "France"}}
        """
        let transport = StubTransport(200, json)
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
        return try client.decode(Data(json.utf8))
    }

    func testACareOverSeveralDaysHasAFirstAndLastDay() throws {
        let care = try care(from: try date(5, 21), to: try date(8, 9))
        XCTAssertNil(care.role(on: try date(4, 12), calendar: calendar))
        XCTAssertEqual(care.role(on: try date(5, 12), calendar: calendar), .first)
        XCTAssertEqual(care.role(on: try date(6, 12), calendar: calendar), .middle)
        XCTAssertEqual(care.role(on: try date(7, 12), calendar: calendar), .middle)
        XCTAssertEqual(care.role(on: try date(8, 12), calendar: calendar), .last)
        XCTAssertNil(care.role(on: try date(9, 12), calendar: calendar))
    }

    func testACareEndingAtMidnightStaysOnOneDay() throws {
        let care = try care(from: try date(5, 22), to: try date(6, 0))
        XCTAssertEqual(care.role(on: try date(5, 12), calendar: calendar), .single)
        XCTAssertNil(care.role(on: try date(6, 12), calendar: calendar))
    }

    func testCaresAreSortedIntoTheDaysTheyCover() throws {
        let short = try care(from: try date(4, 8), to: try date(4, 8, 15))
        let long = try care(from: try date(5, 21), to: try date(7, 9))
        let days = Care.days(of: [short, long], from: try date(4, 12), count: 5, calendar: calendar)
        XCTAssertEqual(days.map(\.cares.count), [1, 1, 1, 1, 0])
    }

    func testDatesWithFractionsOfASecondAreRead() throws {
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")))
        let dates: [Date] = try client.decode(Data(#"["2027-01-04T07:00:00Z", "2027-01-04T07:00:00.25Z"]"#.utf8))
        XCTAssertEqual(dates[1].timeIntervalSince(dates[0]), 0.25, accuracy: 0.001)
    }

    func testCaresAreProposedFromTheRhythmWithinTheTreatment() throws {
        let json = """
        {"id": "\(UUID())", "patient_id": "\(UUID())", "version": 1, "type": "injection",
         "action": "Injection (démo)", "duration_minutes": 15, "start_date": "2027-01-04",
         "end_date": "2027-01-08", "recurrence": {"times": ["08:00", "19:30"], "every_days": 2}}
        """
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")))
        let treatment: Treatment = try client.decode(Data(json.utf8))
        let cares = NewCare.proposed(
            for: treatment, from: try date(1, 0), through: try date(31, 0), nurse: UUID(), calendar: calendar
        )
        // The 4th, 6th and 8th, twice a day.
        let expected = [
            try date(4, 8), try date(4, 19, 30),
            try date(6, 8), try date(6, 19, 30),
            try date(8, 8), try date(8, 19, 30)
        ]
        XCTAssertEqual(cares.map(\.startsAt), expected)
        XCTAssertEqual(cares[0].endsAt, try date(4, 8, 15))
        let later = NewCare.proposed(
            for: treatment, from: try date(5, 0), through: try date(6, 0), nurse: UUID(), calendar: calendar
        )
        XCTAssertEqual(later.count, 2)
    }

    func testCareChangesAreSentWithTheirVersion() async throws {
        let transport = StubTransport(200, "{}")
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
        var update = CareUpdate(try care(from: try date(4, 8), to: try date(4, 8, 15)))
        update.status = .done
        update.note = "RAS"
        try await client.updateCare(UUID(), update, token: "t")
        let request = await transport.requests.last
        let body = try XCTUnwrap(request?.httpBody)
        let sent = try XCTUnwrap(JSONSerialization.jsonObject(with: body) as? [String: Any])
        XCTAssertEqual(sent["version"] as? Int, 1)
        XCTAssertEqual(sent["status"] as? String, "done")
        XCTAssertEqual(sent["starts_at"] as? String, "2027-01-04T07:00:00Z")
        XCTAssertNotNil(sent["nurse_id"])
    }
}
