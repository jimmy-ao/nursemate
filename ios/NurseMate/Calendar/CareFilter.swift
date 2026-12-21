import Foundation

/// Narrows the group calendar to one nurse, one patient, one town, or a mix. It filters
/// the week already loaded, so it asks the API for nothing more.
struct CareFilter: Hashable, Sendable {
    var nurseID: UUID?
    var patientID: UUID?
    /// The town of the patient's home, where the care is given.
    var city: String?

    var isActive: Bool { nurseID != nil || patientID != nil || city != nil }

    func apply(to cares: [Care]) -> [Care] {
        cares.filter { care in
            (nurseID.map { $0 == care.nurseId } ?? true)
                && (patientID.map { $0 == care.patient.id } ?? true)
                && (city.map { Self.sameCity($0, care.patient.city) } ?? true)
        }
    }

    /// The week's towns, once each whatever their case or accents, by name.
    static func cities(in cares: [Care]) -> [String] {
        var seen = Set<String>()
        return cares.map { $0.patient.city.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && seen.insert(key($0)).inserted }
            .sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    private static func sameCity(_ city: String, _ other: String) -> Bool {
        key(city) == key(other.trimmingCharacters(in: .whitespaces))
    }

    private static func key(_ city: String) -> String {
        city.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
    }

    /// The week's patients, by last name, to choose from.
    static func patients(in cares: [Care]) -> [Care.Patient] {
        var seen = Set<UUID>()
        return cares.map(\.patient)
            .filter { seen.insert($0.id).inserted }
            .sorted { ($0.lastName, $0.firstName) < ($1.lastName, $1.firstName) }
    }
}
