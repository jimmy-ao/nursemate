import SwiftUI

struct PatientForm: View {
    private let patientID: UUID?

    @Environment(SessionStore.self) private var session
    @State private var draft: PatientDraft
    @State private var birthDate: Date
    @State private var accessNotes: String
    @State private var groups: [PracticeGroup] = []

    /// Pass nil to add a patient.
    init(patient: Patient?) {
        patientID = patient?.id
        let birthDate = patient?.birthDate.date
            ?? Calendar.current.date(byAdding: .year, value: -70, to: .now) ?? .now
        _birthDate = State(initialValue: birthDate)
        _accessNotes = State(initialValue: patient?.location.accessNotes ?? "")
        _draft = State(initialValue: PatientDraft(
            version: patient?.version,
            firstName: patient?.firstName ?? "",
            lastName: patient?.lastName ?? "",
            birthDate: CalendarDate(birthDate),
            location: patient?.location ?? PatientLocation(country: "France")
        ))
    }

    var body: some View {
        EditSheet(
            title: patientID == nil ? "Add patient" : "Edit patient",
            canSave: canSave,
            save: save
        ) {
            Section {
                LabeledField("First name", text: $draft.firstName)
                LabeledField("Last name", text: $draft.lastName)
                DatePicker("Birth date", selection: $birthDate, in: ...Date.now, displayedComponents: .date)
            } footer: {
                if patientID == nil {
                    Text("Demo version: do not enter any real patient data.")
                }
            }
            Section("Address") {
                LabeledField("Street", text: $draft.location.street)
                LabeledField("Postal code", text: $draft.location.postalCode)
                LabeledField("City", text: $draft.location.city)
                LabeledField("Country", text: $draft.location.country)
                LabeledField("Access notes (door code, floor)", text: $accessNotes, axis: .vertical)
            }
            if groups.count > 1 {
                Picker("Group", selection: $draft.groupId) {
                    ForEach(groups) { Text($0.name).tag(Optional($0.id)) }
                }
            }
        }
        .task {
            guard patientID == nil else { return }
            groups = (try? await session.call { try await $0.groups(token: $1) }) ?? []
            draft.groupId = draft.groupId ?? groups.first?.id
        }
    }

    private var canSave: Bool {
        let location = draft.location
        return [
            draft.firstName, draft.lastName,
            location.street, location.postalCode, location.city, location.country
        ].allSatisfy { !$0.trimmed.isEmpty }
    }

    private func save() async throws {
        var final = draft
        final.birthDate = CalendarDate(birthDate)
        final.location.accessNotes = accessNotes.nilIfBlank
        if patientID == nil, final.groupId == nil {
            // The groups did not load with the form, so try again now.
            final.groupId = try await session.call { try await $0.groups(token: $1) }.first?.id
        }
        try await session.call { [final, patientID] in
            if let patientID {
                try await $0.updatePatient(patientID, final, token: $1)
            } else {
                try await $0.addPatient(final, token: $1)
            }
        }
    }
}
