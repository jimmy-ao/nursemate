import XCTest
@testable import NurseMate

final class HandoverTests: XCTestCase {
    func testNotesAreReadWithTheirReaders() throws {
        let json = """
        [{"id": "\(UUID())", "patient_id": "\(UUID())", "patient_first_name": "Patient",
          "patient_last_name": "Fictif", "care_id": null, "corrects_id": null,
          "corrected_by_id": "\(UUID())", "author_nurse_id": "\(UUID())",
          "author_first_name": "Sacha", "author_last_name": "Exemple",
          "written_at": "2027-01-04T07:00:00.123456Z", "done": "Pansement (démo)",
          "to_watch": null, "priority": "important", "read": false,
          "read_by": [{"nurse_id": "\(UUID())", "read_at": "2027-01-04T07:00:00Z"}]}]
        """
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")))
        let notes: [HandoverNote] = try client.decode(Data(json.utf8))
        XCTAssertEqual(notes.first?.priority, .important)
        XCTAssertEqual(notes.first?.authorName, "Sacha Exemple")
        XCTAssertEqual(notes.first?.readBy.count, 1)
        XCTAssertNotNil(notes.first?.correctedById)
    }

    func testACorrectionNamesTheNoteItCorrects() async throws {
        let transport = StubTransport(201, "{}")
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
        let corrected = UUID()
        let note = NewHandoverNote(done: "Corrigé (démo)", correctsId: corrected)
        try await client.addHandover(note, to: UUID(), token: "t")
        let request = await transport.requests.last
        let sent = try XCTUnwrap(
            JSONSerialization.jsonObject(with: try XCTUnwrap(request?.httpBody)) as? [String: Any]
        )
        XCTAssertEqual(sent["corrects_id"] as? String, corrected.uuidString)
        XCTAssertEqual(sent["priority"] as? String, "normal")
        XCTAssertEqual(request?.httpMethod, "POST")
    }
}
