import XCTest
@testable import NurseMate

final class CareFilterTests: XCTestCase {
    private let camille = UUID()
    private let sacha = UUID()
    private let patientOne = UUID()
    private let patientTwo = UUID()

    private func care(nurse: UUID, patient: UUID, lastName: String, city: String = "Ville-Démo") throws -> Care {
        let json = """
        {"id":"\(UUID())","version":1,"treatment_id":"\(UUID())","nurse_id":"\(nurse)",
         "starts_at":"2027-01-04T07:00:00Z","ends_at":"2027-01-04T07:15:00Z","status":"planned",
         "done_at":null,"note":null,"treatment_type":"injection","action":"Injection (démo)",
         "patient":{"id":"\(patient)","first_name":"Patient","last_name":"\(lastName)",
                    "street":"1 rue de la Démo","postal_code":"75000","city":"\(city)","country":"France"}}
        """
        return try APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com"))).decode(Data(json.utf8))
    }

    func testFiltersByNurseAndPatient() throws {
        let cares = [
            try care(nurse: camille, patient: patientOne, lastName: "Fictif-Un"),
            try care(nurse: sacha, patient: patientOne, lastName: "Fictif-Un"),
            try care(nurse: sacha, patient: patientTwo, lastName: "Fictive-Deux")
        ]
        XCTAssertEqual(CareFilter().apply(to: cares).count, 3)
        XCTAssertEqual(CareFilter(nurseID: sacha).apply(to: cares).count, 2)
        XCTAssertEqual(CareFilter(patientID: patientOne).apply(to: cares).count, 2)
        XCTAssertEqual(CareFilter(nurseID: sacha, patientID: patientOne).apply(to: cares).count, 1)
        XCTAssertFalse(CareFilter().isActive)
        XCTAssertTrue(CareFilter(patientID: patientOne).isActive)
    }

    func testFiltersByTownWhateverTheCaseOrAccents() throws {
        let cares = [
            try care(nurse: camille, patient: patientOne, lastName: "Fictif-Un", city: "Ville-Démo"),
            try care(nurse: sacha, patient: patientTwo, lastName: "Fictive-Deux", city: "ville-demo "),
            try care(nurse: sacha, patient: UUID(), lastName: "Exemple", city: "Bourg-Exemple")
        ]
        XCTAssertEqual(CareFilter.cities(in: cares), ["Bourg-Exemple", "Ville-Démo"])
        XCTAssertEqual(CareFilter(city: "Ville-Démo").apply(to: cares).count, 2)
        XCTAssertEqual(CareFilter(nurseID: sacha, city: "Ville-Démo").apply(to: cares).count, 1)
        XCTAssertTrue(CareFilter(city: "Bourg-Exemple").isActive)
    }

    func testListsEachPatientOnceByName() throws {
        let cares = [
            try care(nurse: camille, patient: patientTwo, lastName: "Fictive-Deux"),
            try care(nurse: sacha, patient: patientOne, lastName: "Fictif-Un"),
            try care(nurse: camille, patient: patientTwo, lastName: "Fictive-Deux")
        ]
        XCTAssertEqual(CareFilter.patients(in: cares).map(\.lastName), ["Fictif-Un", "Fictive-Deux"])
    }
}
