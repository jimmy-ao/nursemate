import XCTest
@testable import NurseMate

final class PatientTests: XCTestCase {
    private let id = UUID()

    private func client(_ transport: StubTransport) throws -> APIClient {
        APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
    }

    private func sentBody(_ transport: StubTransport) async throws -> [String: Any] {
        let request = await transport.requests.last
        let body = try XCTUnwrap(request?.httpBody)
        return try XCTUnwrap(JSONSerialization.jsonObject(with: body) as? [String: Any])
    }

    func testDatesKeepTheirDay() throws {
        let decoded = try JSONDecoder().decode([CalendarDate].self, from: Data(#"["1940-01-01"]"#.utf8))
        XCTAssertEqual(CalendarDate(decoded[0].date), decoded[0])
        XCTAssertEqual(String(data: try JSONEncoder().encode(decoded), encoding: .utf8), #"["1940-01-01"]"#)
    }

    func testAgeChangesOnTheBirthday() throws {
        let birth = try JSONDecoder().decode([CalendarDate].self, from: Data(#"["1940-06-15"]"#.utf8))[0]
        let calendar = Calendar(identifier: .gregorian)
        func day(_ day: Int) throws -> Date {
            try XCTUnwrap(calendar.date(from: DateComponents(year: 2026, month: 6, day: day, hour: 8)))
        }
        XCTAssertEqual(birth.age(on: try day(14)), 85)
        XCTAssertEqual(birth.age(on: try day(15)), 86)
    }

    func testPhoneNumbersBecomeInternational() {
        XCTAssertEqual(PhoneNumber.international("01 99 00 00 01"), "+33199000001")
        XCTAssertEqual(PhoneNumber.international("0033 199 000 001"), "+33199000001")
        XCTAssertEqual(PhoneNumber.international("+33199000001"), "+33199000001")
        XCTAssertNil(PhoneNumber.international("12"))
        XCTAssertNil(PhoneNumber.international("call me"))
    }

    func testChangesCarryTheVersionTheyStartedFrom() async throws {
        let transport = StubTransport(200, "{}")
        let draft = PatientDraft(version: 3, firstName: "Patient", lastName: "Fictif", birthDate: CalendarDate(.now))
        try await client(transport).updatePatient(id, draft, token: "abc")
        let patient = try await sentBody(transport)
        XCTAssertEqual(patient["version"] as? Int, 3)
        XCTAssertNotNil((patient["location"] as? [String: Any])?["postal_code"])

        let contacts = CareContacts(generalPractitioner: GeneralPractitioner(name: "Dr Fictif", professionalId: "0"))
        try await client(transport).updateCareContacts(
            of: id, CareContactsUpdate(version: 4, contacts: contacts), token: "abc"
        )
        let update = try await sentBody(transport)
        XCTAssertEqual(update["version"] as? Int, 4)
        XCTAssertEqual((update["general_practitioner"] as? [String: Any])?["professional_id"] as? String, "0")
    }

    func testHealthItemsKeepTheirKind() async throws {
        let transport = StubTransport(200, """
        {"version":1,"care_contacts":{"general_practitioner":null,"emergency_contact":null,"notes":null},
         "items":[{"id":"\(id)","details":{"kind":"medication","name":"Placebo","prescribed_by":"Dr Fictif",
                   "dosage":null,"frequency":null,"start_date":"2026-01-01","end_date":null}}]}
        """)
        let record = try await client(transport).healthRecord(of: id, token: "abc")
        let details = try XCTUnwrap(record.items.first?.details)
        try await client(transport).saveHealthItem(details, itemID: id, of: id, token: "abc")
        let body = try await sentBody(transport)
        XCTAssertEqual(body["kind"] as? String, "medication")
        XCTAssertEqual(body["prescribed_by"] as? String, "Dr Fictif")
        XCTAssertEqual(body["start_date"] as? String, "2026-01-01")
    }

    func testAConflictIsReported() async throws {
        let transport = StubTransport(409, #"{"code":"conflict","message":""}"#)
        do {
            try await client(transport).setPatient(id, archived: true, token: "abc")
            XCTFail("Expected a conflict")
        } catch {
            XCTAssertEqual(error as? APIError, .conflict)
        }
    }
}
