import SwiftUI

/// Writes a note, or a correction of an earlier one. Notes can't be edited
/// afterwards, so the care record stays reliable.
struct HandoverForm: View {
    let patientID: UUID
    let correcting: HandoverNote?

    @Environment(SessionStore.self) private var session
    @State private var note: NewHandoverNote
    @State private var toWatch: String

    init(patientID: UUID, correcting: HandoverNote?) {
        self.patientID = patientID
        self.correcting = correcting
        _note = State(initialValue: NewHandoverNote(
            done: correcting?.done ?? "",
            priority: correcting?.priority ?? .normal,
            careId: correcting?.careId,
            correctsId: correcting?.id
        ))
        _toWatch = State(initialValue: correcting?.toWatch ?? "")
    }

    var body: some View {
        EditSheet(
            title: correcting == nil ? "Handover note" : "Correct a note",
            canSave: !note.done.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            save: save
        ) {
            Section {
                LabeledField("What was done", text: $note.done, axis: .vertical)
                LabeledField("What to watch (optional)", text: $toWatch, axis: .vertical)
                Toggle("Important", isOn: Binding(
                    get: { note.priority == .important },
                    set: { note.priority = $0 ? .important : .normal }
                ))
            } footer: {
                if correcting == nil {
                    Text("Notes can’t be changed once saved. Demo version: do not enter any real patient data.")
                } else {
                    Text("The earlier note is kept and marked as corrected.")
                }
            }
        }
    }

    private func save() async throws {
        var note = note
        note.done = note.done.trimmingCharacters(in: .whitespacesAndNewlines)
        let toWatch = toWatch.trimmingCharacters(in: .whitespacesAndNewlines)
        note.toWatch = toWatch.isEmpty ? nil : toWatch
        let patientID = patientID
        try await session.call { try await $0.addHandover(note, to: patientID, token: $1) }
    }
}
