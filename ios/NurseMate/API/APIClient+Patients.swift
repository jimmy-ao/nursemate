import Foundation

extension APIClient {
    func groups(token: String) async throws -> [PracticeGroup] {
        try decode(await send("GET", "v1/groups", token: token))
    }

    func patients(archived: Bool, token: String) async throws -> [PatientSummary] {
        let query = [URLQueryItem(name: "archived", value: String(archived))]
        return try decode(await send("GET", "v1/patients", query: query, token: token))
    }

    func patient(_ id: UUID, token: String) async throws -> Patient {
        try decode(await send("GET", path(id), token: token))
    }

    func addPatient(_ draft: PatientDraft, token: String) async throws {
        _ = try await send("POST", "v1/patients", token: token, body: encode(draft))
    }

    func updatePatient(_ id: UUID, _ draft: PatientDraft, token: String) async throws {
        _ = try await send("PUT", path(id), token: token, body: encode(draft))
    }

    func setPatient(_ id: UUID, archived: Bool, token: String) async throws {
        _ = try await send("POST", "\(path(id))/\(archived ? "archive" : "restore")", token: token)
    }

    func healthRecord(of id: UUID, token: String) async throws -> HealthRecord {
        try decode(await send("GET", "\(path(id))/health", token: token))
    }

    func updateCareContacts(of id: UUID, _ update: CareContactsUpdate, token: String) async throws {
        _ = try await send("PUT", "\(path(id))/health/contacts", token: token, body: encode(update))
    }

    /// Adds an item, or replaces the one with `itemID`.
    func saveHealthItem(
        _ details: HealthDetails, itemID: UUID?, of id: UUID, token: String
    ) async throws {
        let items = "\(path(id))/health/items"
        if let itemID {
            _ = try await send("PUT", "\(items)/\(itemID)", token: token, body: encode(details))
        } else {
            _ = try await send("POST", items, token: token, body: encode(details))
        }
    }

    func removeHealthItem(_ itemID: UUID, of id: UUID, token: String) async throws {
        _ = try await send("DELETE", "\(path(id))/health/items/\(itemID)", token: token)
    }

    private func path(_ id: UUID) -> String { "v1/patients/\(id)" }
}
