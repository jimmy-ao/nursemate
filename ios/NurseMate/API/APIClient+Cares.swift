import Foundation

extension APIClient {
    func treatments(of patientID: UUID, token: String) async throws -> [Treatment] {
        try decode(await send("GET", "v1/patients/\(patientID)/treatments", token: token))
    }

    func treatment(_ id: UUID, token: String) async throws -> Treatment {
        try decode(await send("GET", "v1/treatments/\(id)", token: token))
    }

    func addTreatment(_ plan: TreatmentPlan, to patientID: UUID, token: String) async throws {
        _ = try await send("POST", "v1/patients/\(patientID)/treatments", token: token, body: encode(plan))
    }

    func updateTreatment(_ id: UUID, _ update: TreatmentUpdate, token: String) async throws {
        _ = try await send("PUT", "v1/treatments/\(id)", token: token, body: encode(update))
    }

    func scheduleCares(_ cares: [NewCare], for treatmentID: UUID, token: String) async throws {
        let body = try encode(["cares": cares])
        _ = try await send("POST", "v1/treatments/\(treatmentID)/cares", token: token, body: body)
    }

    /// Cares between two times: of the whole group, or of one nurse, patient or treatment.
    func cares(
        from start: Date,
        until end: Date,
        nurse: UUID? = nil,
        treatment: UUID? = nil,
        token: String
    ) async throws -> [Care] {
        var query = [
            URLQueryItem(name: "from", value: start.formatted(.iso8601)),
            URLQueryItem(name: "to", value: end.formatted(.iso8601))
        ]
        if let nurse { query.append(URLQueryItem(name: "nurse_id", value: nurse.uuidString)) }
        if let treatment { query.append(URLQueryItem(name: "treatment_id", value: treatment.uuidString)) }
        return try decode(await send("GET", "v1/cares", query: query, token: token))
    }

    func updateCare(_ id: UUID, _ update: CareUpdate, token: String) async throws {
        _ = try await send("PUT", "v1/cares/\(id)", token: token, body: encode(update))
    }
}
