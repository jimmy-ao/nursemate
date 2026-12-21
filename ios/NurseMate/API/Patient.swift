import Foundation

struct PatientSummary: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let firstName: String
    let lastName: String
    let birthDate: CalendarDate
    let city: String

    var fullName: String { .fullName(firstName, lastName) }
}

struct Patient: Decodable, Identifiable, Sendable {
    let id: UUID
    let version: Int
    let archived: Bool
    let firstName: String
    let lastName: String
    let birthDate: CalendarDate
    let location: PatientLocation

    var fullName: String { .fullName(firstName, lastName) }
}

struct PatientLocation: Codable, Hashable, Sendable {
    var street = ""
    var postalCode = ""
    var city = ""
    var country = ""
    var accessNotes: String?

    var lines: [String] { [street, "\(postalCode) \(city)", country] }

    /// Opens the Maps app directly, without going through a website.
    var mapsURL: URL? {
        var components = URLComponents()
        components.scheme = "maps"
        components.host = ""
        components.queryItems = [URLQueryItem(name: "address", value: lines.joined(separator: ", "))]
        return components.url
    }
}

/// What is sent to add a patient (with a group) or change one (with a version).
struct PatientDraft: Encodable, Sendable {
    var groupId: UUID?
    var version: Int?
    var firstName = ""
    var lastName = ""
    var birthDate: CalendarDate
    var location = PatientLocation()
}

extension String {
    static func fullName(_ first: String, _ last: String) -> String {
        var name = PersonNameComponents()
        name.givenName = first
        name.familyName = last
        return name.formatted()
    }

    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Nil when there is nothing but spaces.
    var nilIfBlank: String? { trimmed.isEmpty ? nil : trimmed }
}
