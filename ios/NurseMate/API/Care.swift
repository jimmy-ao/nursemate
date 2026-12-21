import Foundation

enum CareStatus: String, Codable, CaseIterable, Identifiable, Sendable {
    case planned
    case done
    case missed
    case cancelled

    var id: Self { self }

    var name: String {
        switch self {
        case .planned: String(localized: "Planned")
        case .done: String(localized: "Done")
        case .missed: String(localized: "Missed")
        case .cancelled: String(localized: "Cancelled")
        }
    }

    var symbol: String {
        switch self {
        case .planned: "circle"
        case .done: "checkmark.circle.fill"
        case .missed: "exclamationmark.circle"
        case .cancelled: "xmark.circle"
        }
    }
}

/// A scheduled session of care, with what the round needs to know of the patient.
struct Care: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let version: Int
    let treatmentId: UUID
    let nurseId: UUID
    let startsAt: Date
    let endsAt: Date
    let status: CareStatus
    let doneAt: Date?
    let note: String?
    let treatmentType: TreatmentType
    let action: String
    let patient: Patient

    struct Patient: Decodable, Hashable, Sendable {
        let id: UUID
        let firstName: String
        let lastName: String
        let street: String
        let postalCode: String
        let city: String
        let country: String

        var fullName: String { .fullName(firstName, lastName) }

        var location: PatientLocation {
            PatientLocation(street: street, postalCode: postalCode, city: city, country: country)
        }
    }

    /// Where a day falls in this care. A care over several days shows on each
    /// of them, and its first and last days look different from the others.
    enum DayRole: Equatable {
        case single
        case first
        case middle
        case last
    }

    func role(on day: Date, calendar: Calendar = .current) -> DayRole? {
        let day = calendar.startOfDay(for: day)
        let first = calendar.startOfDay(for: startsAt)
        // A care that ends exactly at midnight does not reach into that day.
        let last = calendar.startOfDay(for: endsAt.addingTimeInterval(-1))
        guard first <= day, day <= last else { return nil }
        return switch (day == first, day == last) {
        case (true, true): .single
        case (true, false): .first
        case (false, true): .last
        case (false, false): .middle
        }
    }

    /// The days from `start` for `count` days, each with the cares that fall on it.
    static func days(
        of cares: [Care], from start: Date, count: Int, calendar: Calendar = .current
    ) -> [(day: Date, cares: [Care])] {
        let first = calendar.startOfDay(for: start)
        return (0..<count).compactMap { offset in
            guard let day = calendar.date(byAdding: .day, value: offset, to: first) else { return nil }
            return (day, cares.filter { $0.role(on: day, calendar: calendar) != nil })
        }
    }
}

struct NewCare: Encodable, Hashable, Sendable {
    let startsAt: Date
    let endsAt: Date
    let nurseId: UUID

    /// One care for each time of the treatment's recurrence, from `from` to
    /// `through` and within the treatment's dates, given by `nurse`.
    static func proposed(
        for treatment: Treatment,
        from: Date,
        through: Date,
        nurse: UUID,
        calendar: Calendar = .current
    ) -> [NewCare] {
        let plan = treatment.plan
        guard let recurrence = plan.recurrence, recurrence.everyDays > 0 else { return [] }
        let start = calendar.startOfDay(for: plan.startDate.date)
        let duration = TimeInterval(plan.durationMinutes * 60)
        var cares: [NewCare] = []
        var day = start
        while day <= calendar.startOfDay(for: through) {
            if day >= calendar.startOfDay(for: from), treatment.covers(day, calendar: calendar) {
                for time in recurrence.times {
                    let parts = time.split(separator: ":").compactMap { Int($0) }
                    guard parts.count == 2,
                          let startsAt = calendar.date(
                              bySettingHour: parts[0], minute: parts[1], second: 0, of: day
                          )
                    else { continue }
                    cares.append(NewCare(
                        startsAt: startsAt, endsAt: startsAt.addingTimeInterval(duration), nurseId: nurse
                    ))
                }
            }
            guard let next = calendar.date(byAdding: .day, value: recurrence.everyDays, to: day) else { break }
            day = next
        }
        return cares.sorted { $0.startsAt < $1.startsAt }
    }
}

/// A change to a care, based on the version that was shown.
struct CareUpdate: Encodable, Sendable {
    let version: Int
    var startsAt: Date
    var endsAt: Date
    var nurseId: UUID
    var status: CareStatus
    var note: String?

    init(_ care: Care) {
        version = care.version
        startsAt = care.startsAt
        endsAt = care.endsAt
        nurseId = care.nurseId
        status = care.status
        note = care.note
    }
}
