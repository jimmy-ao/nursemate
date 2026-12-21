import Foundation

extension APIClient {
    func prescriptions(of patientID: UUID, token: String) async throws -> [Prescription] {
        try decode(await send("GET", "v1/patients/\(patientID)/prescriptions", token: token))
    }

    func addPrescription(
        _ details: PrescriptionDetails, to patientID: UUID, token: String
    ) async throws -> Prescription {
        try decode(await send("POST", "v1/patients/\(patientID)/prescriptions", token: token, body: encode(details)))
    }

    /// Uploads one page: asks for a link, sends the photo straight to private
    /// storage, then has the API check it.
    func addPage(_ photo: PreparedPhoto, to prescriptionID: UUID, token: String) async throws {
        let body = try encode(["content_type": PreparedPhoto.contentType])
        let upload: PageUpload = try decode(
            await send("POST", "v1/prescriptions/\(prescriptionID)/pages", token: token, body: body)
        )
        var request = URLRequest(url: upload.uploadUrl)
        request.httpMethod = "PUT"
        request.setValue(PreparedPhoto.contentType, forHTTPHeaderField: "Content-Type")
        request.httpBody = photo.data
        try await sendToStorage(request)
        _ = try await send("POST", "v1/prescription-pages/\(upload.pageId)/complete", token: token)
    }

    /// The photo of one page, held in memory only.
    func pagePhoto(_ pageID: UUID, token: String) async throws -> Data {
        let link: PhotoLink = try decode(await send("GET", "v1/prescription-pages/\(pageID)/photo", token: token))
        return try await sendToStorage(URLRequest(url: link.url))
    }
}
