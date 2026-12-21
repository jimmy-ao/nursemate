import SwiftUI

struct PrescriptionForm: View {
    let patientID: UUID

    @Environment(SessionStore.self) private var session
    @State private var details = PrescriptionDetails(prescriberName: "", prescribedOn: CalendarDate(.now))
    @State private var notes = ""

    var body: some View {
        EditSheet(
            title: "Add prescription",
            canSave: !details.prescriberName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            save: save
        ) {
            Section {
                LabeledField("Prescriber", text: $details.prescriberName)
                DatePicker(
                    "Date on the prescription",
                    selection: Binding(
                        get: { details.prescribedOn.date }, set: { details.prescribedOn = CalendarDate($0) }
                    ),
                    in: ...Date.now,
                    displayedComponents: .date
                )
                OptionalDateField("Valid until", date: $details.validUntil)
                LabeledField("Notes", text: $notes, axis: .vertical)
            } footer: {
                Text("You can photograph its pages next. Demo version: do not enter any real patient data.")
            }
        }
    }

    private func save() async throws {
        var details = details
        details.prescriberName = details.prescriberName.trimmingCharacters(in: .whitespacesAndNewlines)
        let notes = notes.trimmingCharacters(in: .whitespacesAndNewlines)
        details.notes = notes.isEmpty ? nil : notes
        let patientID = patientID
        _ = try await session.call { try await $0.addPrescription(details, to: patientID, token: $1) }
    }
}
