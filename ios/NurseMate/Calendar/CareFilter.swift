import Foundation

/// Narrows the group calendar to one nurse, one patient, or both. It filters
/// the week already loaded, so it asks the API for nothing more.
struct CareFilter: Hashable, Sendable {
    var nurseID: UUID?
    var patientID: UUID?

    var isActive: Bool { nurseID != nil || patientID != nil }

    func apply(to cares: [Care]) -> [Care] {
        cares.filter { care in
            (nurseID.map { $0 == care.nurseId } ?? true)
                && (patientID.map { $0 == care.patient.id } ?? true)
        }
    }

    /// The week's patients, by last name, to choose from.
    static func patients(in cares: [Care]) -> [Care.Patient] {
        var seen = Set<UUID>()
        return cares.map(\.patient)
            .filter { seen.insert($0.id).inserted }
            .sorted { ($0.lastName, $0.firstName) < ($1.lastName, $1.firstName) }
    }
}
