import XCTest
@testable import NurseMate

final class ProfileDraftTests: XCTestCase {
    private func nurse(phone: String?) throws -> Nurse {
        let phoneJSON = phone.map { "\"" + $0 + "\"" } ?? "null"
        let json = """
        {"id":"00000000-0000-0000-0000-000000000001","first_name":"Camille","last_name":"Démo",
         "phone_number":\(phoneJSON),"email":"camille.demo@example.com",
         "location":{"street":"1 rue de la Démo","postal_code":"75000","city":"Ville-Démo","country":"France"}}
        """
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try decoder.decode(Nurse.self, from: Data(json.utf8))
    }

    func testPhoneNumbersMustBeInternational() throws {
        var draft = ProfileDraft(try nurse(phone: nil))
        XCTAssertTrue(draft.canSave)
        draft.phoneNumber = "06 12 34 56 78"
        XCTAssertFalse(draft.hasValidPhone)
        draft.phoneNumber = "+33 6 12 34 56 78"
        XCTAssertTrue(draft.hasValidPhone)
        XCTAssertEqual(draft.cleaned.phoneNumber, "+33612345678")
    }

    func testNamesAreRequiredAndBlankLinesDropped() throws {
        var draft = ProfileDraft(try nurse(phone: "+33199000009"))
        draft.firstName = "  "
        XCTAssertFalse(draft.canSave)
        draft.firstName = " Camille "
        draft.location.street = "   "
        XCTAssertEqual(draft.cleaned.firstName, "Camille")
        XCTAssertNil(draft.cleaned.location.street)
    }

    func testARemovedPhoneIsSentAsNull() throws {
        var draft = ProfileDraft(try nurse(phone: "+33199000009"))
        draft.phoneNumber = " "
        let encoder = JSONEncoder()
        encoder.keyEncodingStrategy = .convertToSnakeCase
        let object = try JSONSerialization.jsonObject(with: encoder.encode(draft.cleaned)) as? [String: Any]
        XCTAssertTrue(object?["phone_number"] is NSNull)
        XCTAssertEqual(object?["first_name"] as? String, "Camille")
    }
}
