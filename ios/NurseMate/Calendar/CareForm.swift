import SwiftUI

/// Records what happened at a care, or moves or reassigns it.
struct CareForm: View {
    let care: Care
    let nurses: [Nurse]

    @Environment(SessionStore.self) private var session
    @State private var update: CareUpdate
    @State private var note: String

    init(care: Care, nurses: [Nurse]) {
        self.care = care
        self.nurses = nurses
        _update = State(initialValue: CareUpdate(care))
        _note = State(initialValue: care.note ?? "")
    }

    var body: some View {
        EditSheet(title: "Care", canSave: update.endsAt > update.startsAt, save: save) {
            Section {
                Text(care.patient.fullName).font(.headline)
                Label(care.action, systemImage: care.treatmentType.symbol)
                if let url = care.patient.location.mapsURL {
                    Link(destination: url) {
                        Label(care.patient.location.lines.joined(separator: ", "), systemImage: "map")
                    }
                }
            }
            Section {
                Picker("Status", selection: $update.status) {
                    ForEach(CareStatus.allCases) { Text($0.name).tag($0) }
                }
                .pickerStyle(.segmented)
                LabeledField("Note", text: $note, axis: .vertical)
            } footer: {
                Text("What was done, or why it was not. Demo version: do not enter any real patient data.")
            }
            Section {
                Picker("Nurse", selection: $update.nurseId) {
                    ForEach(nurses) { Text($0.fullName).tag($0.id) }
                }
                DatePicker("Start", selection: $update.startsAt)
                DatePicker("End", selection: $update.endsAt, in: update.startsAt...)
            }
        }
    }

    private func save() async throws {
        var update = update
        let note = note.trimmingCharacters(in: .whitespacesAndNewlines)
        update.note = note.isEmpty ? nil : note
        let id = care.id
        try await session.call { try await $0.updateCare(id, update, token: $1) }
    }
}
