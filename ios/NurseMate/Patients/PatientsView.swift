import SwiftUI

struct PatientsView: View {
    @Environment(SessionStore.self) private var session
    @State private var showsArchived = false
    @State private var isAdding = false
    @State private var additions = 0
    @State private var search = ""

    var body: some View {
        NavigationStack {
            RemoteContent(id: [showsArchived ? 1 : 0, additions]) {
                let archived = showsArchived
                return try await session.call { try await $0.patients(archived: archived, token: $1) }
            } content: { patients in
                list(patients)
            }
            .navigationTitle(showsArchived ? "Archived patients" : "Patients")
            .navigationDestination(for: UUID.self) { PatientView(id: $0) }
            .searchable(text: $search)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Toggle("Archived patients", systemImage: "archivebox", isOn: $showsArchived)
                }
                ToolbarItem(placement: .primaryAction) {
                    Button("Add patient", systemImage: "plus") { isAdding = true }
                }
            }
            .sheet(isPresented: $isAdding) {
                additions += 1
            } content: {
                PatientForm(patient: nil)
            }
        }
    }

    @ViewBuilder
    private func list(_ patients: [PatientSummary]) -> some View {
        let matches = patients.filter { search.isEmpty || $0.fullName.localizedStandardContains(search) }
        if patients.isEmpty {
            ContentUnavailableView(
                showsArchived ? "No archived patients" : "No patients yet",
                systemImage: "person.text.rectangle"
            )
        } else if matches.isEmpty {
            ContentUnavailableView.search(text: search)
        } else {
            List(matches) { patient in
                NavigationLink(value: patient.id) {
                    VStack(alignment: .leading) {
                        Text(patient.fullName)
                        Text("\(patient.birthDate.formatted), \(patient.city)")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
    }
}
