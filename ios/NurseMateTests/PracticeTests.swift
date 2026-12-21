import XCTest
@testable import NurseMate

final class PracticeTests: XCTestCase {
    private func client(_ transport: StubTransport) throws -> APIClient {
        APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
    }

    func testJoiningSendsTheCode() async throws {
        let group = #"{"id":"00000000-0000-0000-0000-000000000001","name":"Cabinet démo","member_ids":[]}"#
        let transport = StubTransport(200, group)
        let joined = try await client(transport).join(code: "K7MQP-2XWHD", token: "abc")
        XCTAssertEqual(joined.name, "Cabinet démo")
        let request = await transport.requests.last
        XCTAssertEqual(request?.url?.path(), "/v1/invites/accept")
        let body = try XCTUnwrap(request?.httpBody)
        XCTAssertEqual(try JSONDecoder().decode([String: String].self, from: body), ["code": "K7MQP-2XWHD"])
    }

    func testRefusalsAreTold() async throws {
        let transport = StubTransport(409, #"{"code":"already_member","message":""}"#)
        do {
            _ = try await client(transport).join(code: "K7MQP-2XWHD", token: "abc")
            XCTFail("Expected a refusal")
        } catch {
            XCTAssertEqual(error as? APIError, .alreadyMember)
        }
        XCTAssertEqual(APIError(code: "too_many_invites"), .tooManyInvites)
        XCTAssertEqual(APIError(code: "something_new"), .unexpected)
    }

    func testRemovingANurseCallsTheirMembership() async throws {
        let transport = StubTransport(204, "")
        let group = try XCTUnwrap(UUID(uuidString: "00000000-0000-0000-0000-000000000001"))
        let nurse = try XCTUnwrap(UUID(uuidString: "00000000-0000-0000-0000-000000000002"))
        try await client(transport).remove(nurse, from: group, token: "abc")
        let request = await transport.requests.last
        XCTAssertEqual(request?.httpMethod, "DELETE")
        XCTAssertEqual(request?.url?.path(), "/v1/groups/\(group.uuidString)/members/\(nurse.uuidString)")
        XCTAssertEqual(APIError(code: "nurse_has_planned_cares"), .nurseHasPlannedCares)
    }

    func testOnlyLettersAndDigitsCountTowardsACode() {
        XCTAssertEqual("k7mqp 2xwhd-".count(where: \.isASCIIAlphanumeric), 10)
        XCTAssertFalse(Character("é").isASCIIAlphanumeric)
    }
}
