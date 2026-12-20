import SwiftUI

struct HealthView: View {
    let patientID: UUID

    private enum Sheet: Identifiable {
        case contacts
        case item(HealthItem)
        case new(HealthDetails)

        var id: String {
            switch self {
            case .contacts: "contacts"
            case .item(let item): item.id.uuidString
            case .new: "new"
            }
        }
    }

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var sheet: Sheet?

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [patientID] in try await $0.healthRecord(of: patientID, token: $1) }
        } content: { record in
            details(record)
        }
        .navigationTitle("Health information")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func details(_ record: HealthRecord) -> some View {
        List {
            severeAllergies(record.items)
            items("Allergies", record.items, new: .allergy(.init())) {
                if case .allergy = $0 { true } else { false }
            }
            items("Conditions", record.items, new: .condition(.init())) {
                if case .condition = $0 { true } else { false }
            }
            items("Medications", record.items, new: .medication(.init())) {
                if case .medication = $0 { true } else { false }
            }
            CareContactsSections(contacts: record.careContacts)
            Button("Edit contacts and notes") { sheet = .contacts }
        }
        .sheet(item: $sheet) {
            changes += 1
        } content: { sheet in
            switch sheet {
            case .contacts:
                CareContactsForm(patientID: patientID, record: record)
            case .item(let item):
                HealthItemForm(patientID: patientID, itemID: item.id, details: item.details)
            case .new(let details):
                HealthItemForm(patientID: patientID, itemID: nil, details: details)
            }
        }
    }

    @ViewBuilder
    private func severeAllergies(_ items: [HealthItem]) -> some View {
        let substances = items.compactMap { item -> String? in
            guard case .allergy(let allergy) = item.details, allergy.severity == .severe else { return nil }
            return allergy.substance
        }
        if !substances.isEmpty {
            Section {
                Label {
                    VStack(alignment: .leading) {
                        Text("Severe allergy").font(.headline)
                        Text(substances.formatted())
                    }
                } icon: {
                    Image(systemName: "exclamationmark.octagon.fill").foregroundStyle(.red)
                }
            }
            .listRowBackground(Color.red.opacity(0.15))
        }
    }

    private func items(
        _ title: LocalizedStringKey,
        _ items: [HealthItem],
        new: HealthDetails,
        where belongs: (HealthDetails) -> Bool
    ) -> some View {
        Section(title) {
            ForEach(items.filter { belongs($0.details) }) { item in
                Button { sheet = .item(item) } label: {
                    HealthItemRow(details: item.details)
                }
                .foregroundStyle(.primary)
            }
            Button("Add", systemImage: "plus") { sheet = .new(new) }
                .accessibilityHint(Text(title))
        }
    }
}
