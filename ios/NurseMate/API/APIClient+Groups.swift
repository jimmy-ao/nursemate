import Foundation

/// A one-time code for a colleague to join a practice. The server keeps only
/// its hash, so it can't be shown again.
struct PracticeInvite: Decodable, Sendable {
    let code: String
    let expiresAt: Date
}

extension APIClient {
    func createGroup(named name: String, token: String) async throws -> PracticeGroup {
        try decode(await send("POST", "v1/groups", token: token, body: encode(["name": name])))
    }

    func invite(to groupID: UUID, token: String) async throws -> PracticeInvite {
        try decode(await send("POST", "v1/groups/\(groupID)/invites", token: token))
    }

    func join(code: String, token: String) async throws -> PracticeGroup {
        try decode(await send("POST", "v1/invites/accept", token: token, body: encode(["code": code])))
    }

    func rename(_ groupID: UUID, to name: String, token: String) async throws -> PracticeGroup {
        try decode(await send("PATCH", "v1/groups/\(groupID)", token: token, body: encode(["name": name])))
    }

    func remove(_ nurseID: UUID, from groupID: UUID, token: String) async throws {
        _ = try await send("DELETE", "v1/groups/\(groupID)/members/\(nurseID)", token: token)
    }

    func leave(_ groupID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/groups/\(groupID)/leave", token: token)
    }
}
