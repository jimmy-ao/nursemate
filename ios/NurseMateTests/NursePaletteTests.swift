import XCTest
@testable import NurseMate

final class NursePaletteTests: XCTestCase {
    private func nurses(_ count: Int) throws -> [Nurse] {
        try (0..<count).map { index in
            let json = """
            {"id":"\(UUID())","first_name":"Démo\(index)","last_name":"Exemple","phone_number":null,
             "email":"demo\(index)@example.com",
             "location":{"street":null,"postal_code":null,"city":null,"country":null}}
            """
            return try APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com"))).decode(Data(json.utf8))
        }
    }

    func testEachNurseOfASmallPracticeHasTheirOwnColour() throws {
        let team = try nurses(NursePalette.colors.count)
        let indexes = team.compactMap { NursePalette.index(of: $0.id, in: team) }
        XCTAssertEqual(Set(indexes).count, team.count)
    }

    func testColoursRepeatOnlyPastThePalette() throws {
        let team = try nurses(NursePalette.colors.count + 1)
        XCTAssertEqual(NursePalette.index(of: team[NursePalette.colors.count].id, in: team), 0)
        XCTAssertNil(NursePalette.index(of: UUID(), in: team))
    }
}
