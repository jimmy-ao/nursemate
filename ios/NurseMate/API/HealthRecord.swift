import Foundation

struct HealthRecord: Decodable, Sendable {
    let version: Int
    let careContacts: CareContacts
    let items: [HealthItem]
}

struct CareContacts: Codable, Sendable {
    var generalPractitioner: GeneralPractitioner?
    var emergencyContact: EmergencyContact?
    var notes: String?
}

struct GeneralPractitioner: Codable, Sendable {
    var name: String
    var phone: String?
    var email: String?
    var address: String?
    var professionalId: String?
}

struct EmergencyContact: Codable, Sendable {
    var name: String
    var relationship: String?
    var phone: String
}

struct CareContactsUpdate: Encodable, Sendable {
    let version: Int
    let contacts: CareContacts

    private enum CodingKeys: CodingKey { case version }

    func encode(to encoder: any Encoder) throws {
        try contacts.encode(to: encoder)
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(version, forKey: .version)
    }
}

struct HealthItem: Decodable, Identifiable, Sendable {
    let id: UUID
    let details: HealthDetails
}

/// An allergy, condition or medication, told apart by `kind` in the API.
enum HealthDetails: Codable, Sendable {
    case allergy(Allergy)
    case condition(Condition)
    case medication(Medication)

    struct Allergy: Codable, Sendable {
        var substance = ""
        var reaction: String?
        var severity = Severity.mild
    }

    enum Severity: String, Codable, CaseIterable, Sendable {
        case mild, moderate, severe
    }

    struct Condition: Codable, Sendable {
        var name = ""
        var since: CalendarDate?
        var notes: String?
    }

    struct Medication: Codable, Sendable {
        var name = ""
        var dosage: String?
        var frequency: String?
        var prescribedBy: String?
        var startDate: CalendarDate?
        var endDate: CalendarDate?
    }

    private enum Kind: String, Codable { case allergy, condition, medication }
    private enum CodingKeys: CodingKey { case kind }

    init(from decoder: any Decoder) throws {
        let kind = try decoder.container(keyedBy: CodingKeys.self).decode(Kind.self, forKey: .kind)
        self = switch kind {
        case .allergy: .allergy(try Allergy(from: decoder))
        case .condition: .condition(try Condition(from: decoder))
        case .medication: .medication(try Medication(from: decoder))
        }
    }

    func encode(to encoder: any Encoder) throws {
        let kind: Kind
        switch self {
        case .allergy(let allergy):
            try allergy.encode(to: encoder)
            kind = .allergy
        case .condition(let condition):
            try condition.encode(to: encoder)
            kind = .condition
        case .medication(let medication):
            try medication.encode(to: encoder)
            kind = .medication
        }
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(kind, forKey: .kind)
    }
}
