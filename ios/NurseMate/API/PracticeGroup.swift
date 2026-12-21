import Foundation

/// Nurses who share patients.
struct PracticeGroup: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let name: String
    let memberIds: [UUID]
}
