import Foundation

extension APIClient {
    func handovers(of patientID: UUID, token: String) async throws -> [HandoverNote] {
        try decode(await send("GET", "v1/patients/\(patientID)/handovers", token: token))
    }

    /// Notes of the last 30 days that the signed-in nurse has not read.
    func unreadHandovers(token: String) async throws -> [HandoverNote] {
        try decode(await send("GET", "v1/handovers/unread", token: token))
    }

    /// How many notes `unreadHandovers` would return, without their content.
    func unreadHandoverCount(token: String) async throws -> Int {
        struct Count: Decodable { let count: Int }
        let count: Count = try decode(await send("GET", "v1/handovers/unread/count", token: token))
        return count.count
    }

    func addHandover(_ note: NewHandoverNote, to patientID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/patients/\(patientID)/handovers", token: token, body: encode(note))
    }

    func markRead(_ noteID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/handovers/\(noteID)/read", token: token)
    }
}
