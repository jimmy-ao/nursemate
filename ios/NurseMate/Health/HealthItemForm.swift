import SwiftUI

/// Adds or edits one allergy, condition or medication.
struct HealthItemForm: View {
    let patientID: UUID
    /// Nil to add an item.
    let itemID: UUID?

    @Environment(SessionStore.self) private var session
    @Environment(\.dismiss) private var dismiss
    @State private var details: HealthDetails
    @State private var isConfirmingRemoval = false
    @State private var errorMessage: String?

    init(patientID: UUID, itemID: UUID?, details: HealthDetails) {
        self.patientID = patientID
        self.itemID = itemID
        _details = State(initialValue: details)
    }

    var body: some View {
        EditSheet(title: title, canSave: canSave, save: save) {
            Section { fields }
            if itemID != nil {
                Section {
                    Button("Remove", role: .destructive) { isConfirmingRemoval = true }
                        .confirmationDialog(
                            "Remove this from the patient’s record?",
                            isPresented: $isConfirmingRemoval,
                            titleVisibility: .visible
                        ) {
                            Button("Remove", role: .destructive, action: remove)
                        } message: {
                            Text("The removed information stays in the record’s history.")
                        }
                } footer: {
                    if let errorMessage {
                        Text(errorMessage).foregroundStyle(.red)
                    }
                }
            }
        }
    }

    private var title: LocalizedStringKey {
        switch details {
        case .allergy: "Allergy"
        case .condition: "Condition"
        case .medication: "Medication"
        }
    }

    @ViewBuilder
    private var fields: some View {
        switch details {
        case .allergy(let allergy):
            let binding = Binding(get: { allergy }, set: { details = .allergy($0) })
            LabeledField("Substance", text: binding.substance)
            LabeledField("Reaction", text: binding.reaction.orEmpty)
            Picker("Severity", selection: binding.severity) {
                ForEach(HealthDetails.Severity.allCases, id: \.self) { Text($0.name) }
            }
        case .condition(let condition):
            let binding = Binding(get: { condition }, set: { details = .condition($0) })
            LabeledField("Name", text: binding.name)
            OptionalDateField("Start date", date: binding.since)
            LabeledField("Notes", text: binding.notes.orEmpty, axis: .vertical)
        case .medication(let medication):
            let binding = Binding(get: { medication }, set: { details = .medication($0) })
            LabeledField("Name", text: binding.name)
            LabeledField("Dosage", text: binding.dosage.orEmpty)
            LabeledField("Frequency", text: binding.frequency.orEmpty)
            LabeledField("Prescribed by", text: binding.prescribedBy.orEmpty)
            OptionalDateField("Start date", date: binding.startDate)
            OptionalDateField("End date", date: binding.endDate)
        }
    }

    private var canSave: Bool {
        switch details {
        case .allergy(let allergy):
            !allergy.substance.trimmed.isEmpty
        case .condition(let condition):
            !condition.name.trimmed.isEmpty
        case .medication(let medication):
            !medication.name.trimmed.isEmpty
                && (medication.endDate?.date ?? .distantFuture) >= (medication.startDate?.date ?? .distantPast)
        }
    }

    private func save() async throws {
        try await session.call { [details, itemID, patientID] in
            try await $0.saveHealthItem(details, itemID: itemID, of: patientID, token: $1)
        }
    }

    private func remove() {
        guard let itemID else { return }
        Task {
            do {
                try await session.call { [patientID] in
                    try await $0.removeHealthItem(itemID, of: patientID, token: $1)
                }
                dismiss()
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
            }
        }
    }
}

extension Binding where Value == String? {
    /// Shows nil as an empty field, and stores an empty field as nil.
    var orEmpty: Binding<String> {
        Binding<String>(
            get: { wrappedValue ?? "" },
            set: { wrappedValue = $0.isEmpty ? nil : $0 }
        )
    }
}
