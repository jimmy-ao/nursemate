import Foundation

/// A note between nurses of a practice on a patient. Never edited: a
/// correction is a new note that names the note it corrects.
struct HandoverNote: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let patientId: UUID
    let patientFirstName: String
    let patientLastName: String
    let careId: UUID?
    let correctsId: UUID?
    let correctedById: UUID?
    let authorNurseId: UUID
    let authorFirstName: String
    let authorLastName: String
    let writtenAt: Date
    let done: String
    let toWatch: String?
    let priority: Priority
    let read: Bool
    let readBy: [Reader]

    enum Priority: String, Codable, Sendable {
        case normal
        case important
    }

    struct Reader: Decodable, Hashable, Sendable {
        let nurseId: UUID
        let readAt: Date
    }

    var patientName: String { .fullName(patientFirstName, patientLastName) }
    var authorName: String { .fullName(authorFirstName, authorLastName) }
}

struct NewHandoverNote: Encodable, Sendable {
    var done = ""
    var toWatch: String?
    var priority = HandoverNote.Priority.normal
    var careId: UUID?
    var correctsId: UUID?
}
