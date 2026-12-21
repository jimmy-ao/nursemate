import SwiftUI

/// A patient's treatments, newest first.
struct TreatmentsView: View {
    let patientID: UUID

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var isAdding = false

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [patientID] in try await $0.treatments(of: patientID, token: $1) }
        } content: { treatments in
            if treatments.isEmpty {
                ContentUnavailableView {
                    Label("No treatments yet", systemImage: "cross.case")
                } description: {
                    Text("Add the treatments on the patient’s prescription, then schedule their cares.")
                } actions: {
                    Button("Add treatment") { isAdding = true }
                }
            } else {
                List(treatments) { treatment in
                    NavigationLink {
                        TreatmentView(id: treatment.id)
                    } label: {
                        TreatmentRow(plan: treatment.plan)
                    }
                }
            }
        }
        .navigationTitle("Treatments")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Button("Add treatment", systemImage: "plus") { isAdding = true }
        }
        .sheet(isPresented: $isAdding) {
            changes += 1
        } content: {
            TreatmentForm(patientID: patientID, treatment: nil)
        }
    }
}

struct TreatmentRow: View {
    let plan: TreatmentPlan

    var body: some View {
        Label {
            VStack(alignment: .leading, spacing: 2) {
                Text(plan.type.name).font(.headline)
                Text(plan.action).lineLimit(2)
                Text(plan.period).font(.footnote).foregroundStyle(.secondary)
            }
        } icon: {
            Image(systemName: plan.type.symbol)
        }
    }
}

extension TreatmentPlan {
    var period: String {
        let start = startDate.date.formatted(date: .abbreviated, time: .omitted)
        guard let endDate else { return String(localized: "From \(start)") }
        let end = endDate.date.formatted(date: .abbreviated, time: .omitted)
        return String(localized: "\(start) to \(end)")
    }

    var rhythm: String? {
        guard let recurrence else { return nil }
        let times = recurrence.times.joined(separator: ", ")
        return recurrence.everyDays == 1
            ? String(localized: "Every day at \(times)")
            : String(localized: "Every \(recurrence.everyDays) days at \(times)")
    }
}
