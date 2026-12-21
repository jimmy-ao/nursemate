import Foundation

struct Prescription: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let patientId: UUID
    let details: PrescriptionDetails
    let createdAt: Date
    /// Pages whose photo has been uploaded and checked, in order.
    let pages: [Page]

    struct Page: Decodable, Identifiable, Hashable, Sendable {
        let id: UUID
        let contentType: String
        let sizeBytes: Int
        let sha256: String
    }

    private enum CodingKeys: CodingKey { case id, patientId, createdAt, pages }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(UUID.self, forKey: .id)
        patientId = try container.decode(UUID.self, forKey: .patientId)
        createdAt = try container.decode(Date.self, forKey: .createdAt)
        pages = try container.decode([Page].self, forKey: .pages)
        details = try PrescriptionDetails(from: decoder)
    }

    var title: String {
        let date = details.prescribedOn.date.formatted(date: .abbreviated, time: .omitted)
        return String(localized: "\(details.prescriberName), \(date)")
    }
}

struct PrescriptionDetails: Codable, Hashable, Sendable {
    var prescriberName: String
    var prescribedOn: CalendarDate
    var validUntil: CalendarDate?
    var notes: String?
}

/// Where to upload one page's photo, for a few minutes.
struct PageUpload: Decodable, Sendable {
    let pageId: UUID
    let uploadUrl: URL
    let expiresAt: Date
}

struct PhotoLink: Decodable, Sendable {
    let url: URL
    let expiresAt: Date
}
