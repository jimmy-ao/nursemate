import Foundation

extension APIClient {
    func handovers(of patientID: UUID, token: String) async throws -> [HandoverNote] {
        try decode(await send("GET", "v1/patients/\(patientID)/handovers", token: token))
    }

    /// Notes of the last 30 days that the signed-in nurse has not read.
    func unreadHandovers(token: String) async throws -> [HandoverNote] {
        try decode(await send("GET", "v1/handovers/unread", token: token))
    }

    func addHandover(_ note: NewHandoverNote, to patientID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/patients/\(patientID)/handovers", token: token, body: encode(note))
    }

    func markRead(_ noteID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/handovers/\(noteID)/read", token: token)
    }
}
