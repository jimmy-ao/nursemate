import SwiftUI

/// Who the patient is and where care is given. Health information is one step
/// further, because opening it is logged separately.
struct PatientView: View {
    let id: UUID

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var isEditing = false
    @State private var isConfirmingArchive = false
    @State private var errorMessage: String?

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [id] in try await $0.patient(id, token: $1) }
        } content: { patient in
            details(patient)
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    private func details(_ patient: Patient) -> some View {
        List {
            Section {
                LabeledContent("Birth date", value: patient.birthDate.formatted)
                LabeledContent("Age", value: "\(patient.birthDate.age())")
            }
            Section("Address") {
                Text(patient.location.lines.joined(separator: "\n"))
                if let notes = patient.location.accessNotes {
                    Label(notes, systemImage: "key")
                }
                if let url = patient.location.mapsURL {
                    Link(destination: url) {
                        Label("Open in Maps", systemImage: "map")
                    }
                }
            }
            recordSection(patient)
            archiveSection(patient)
        }
        .navigationTitle(patient.fullName)
        .toolbar {
            Button("Edit") { isEditing = true }
        }
        .sheet(isPresented: $isEditing) {
            changes += 1
        } content: {
            PatientForm(patient: patient)
        }
    }

    /// Parts of the care record, each opened on its own and logged.
    private func recordSection(_ patient: Patient) -> some View {
        Section {
            NavigationLink {
                HealthView(patientID: patient.id)
            } label: {
                Label("Health information", systemImage: "heart.text.square")
            }
            NavigationLink {
                TreatmentsView(patientID: patient.id)
            } label: {
                Label("Treatments and cares", systemImage: "cross.case")
            }
            NavigationLink {
                PrescriptionsView(patientID: patient.id)
            } label: {
                Label("Prescriptions", systemImage: "doc.text.image")
            }
            NavigationLink {
                HandoversView(patientID: patient.id)
            } label: {
                Label("Handover notes", systemImage: "text.bubble")
            }
        } footer: {
            Text("Each time you open a patient’s record, it is logged.")
        }
    }

    private func archiveSection(_ patient: Patient) -> some View {
        Section {
            if patient.archived {
                Button("Restore patient") { setArchived(false) }
            } else {
                Button("Archive patient", role: .destructive) { isConfirmingArchive = true }
                    .confirmationDialog(
                        "Archive this patient?",
                        isPresented: $isConfirmingArchive,
                        titleVisibility: .visible
                    ) {
                        Button("Archive patient", role: .destructive) { setArchived(true) }
                    } message: {
                        Text("Nothing is deleted. You can restore the patient later.")
                    }
            }
        } footer: {
            if let errorMessage {
                Text(errorMessage).foregroundStyle(.red)
            }
        }
    }

    private func setArchived(_ archived: Bool) {
        Task {
            do {
                try await session.call { [id] in
                    try await $0.setPatient(id, archived: archived, token: $1)
                }
                errorMessage = nil
                changes += 1
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
            }
        }
    }
}
