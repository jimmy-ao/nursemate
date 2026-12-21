import Foundation

enum TreatmentType: String, Codable, CaseIterable, Identifiable, Sendable {
    case injection
    case dressing
    case medication
    case vitalsCheck = "vitals_check"
    case other

    var id: Self { self }

    var name: String {
        switch self {
        case .injection: String(localized: "Injection")
        case .dressing: String(localized: "Dressing")
        case .medication: String(localized: "Medication")
        case .vitalsCheck: String(localized: "Vitals check")
        case .other: String(localized: "Other care")
        }
    }

    var symbol: String {
        switch self {
        case .injection: "syringe"
        case .dressing: "bandage"
        case .medication: "pills"
        case .vitalsCheck: "heart.text.clipboard"
        case .other: "cross.case"
        }
    }
}

/// When care happens, in local time.
struct Recurrence: Codable, Hashable, Sendable {
    /// Times of day, such as "08:00".
    var times: [String]
    /// 1 for every day, 2 for every other day.
    var everyDays: Int
}

/// What is done for a patient and when, as prescribed.
struct TreatmentPlan: Codable, Hashable, Sendable {
    var type: TreatmentType
    var action: String
    var durationMinutes: Int
    var startDate: CalendarDate
    var endDate: CalendarDate?
    var recurrence: Recurrence?
    /// The prescription this treatment carries out.
    var prescriptionId: UUID?
}

struct Treatment: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let patientId: UUID
    let version: Int
    let plan: TreatmentPlan

    private enum CodingKeys: CodingKey { case id, patientId, version }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(UUID.self, forKey: .id)
        patientId = try container.decode(UUID.self, forKey: .patientId)
        version = try container.decode(Int.self, forKey: .version)
        plan = try TreatmentPlan(from: decoder)
    }

    /// Whether the treatment covers this day.
    func covers(_ day: Date, calendar: Calendar = .current) -> Bool {
        let start = calendar.startOfDay(for: plan.startDate.date)
        let end = plan.endDate.map { calendar.startOfDay(for: $0.date) } ?? .distantFuture
        let day = calendar.startOfDay(for: day)
        return start <= day && day <= end
    }
}

/// A change to a treatment, based on the version that was shown.
struct TreatmentUpdate: Encodable, Sendable {
    let version: Int
    let plan: TreatmentPlan

    func encode(to encoder: any Encoder) throws {
        try plan.encode(to: encoder)
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(version, forKey: .version)
    }

    private enum CodingKeys: CodingKey { case version }
}
