import SwiftUI

/// One treatment and its cares over the coming weeks.
struct TreatmentView: View {
    let id: UUID

    private struct Details: Sendable {
        let treatment: Treatment
        let cares: [Care]
        let nurses: [Nurse]
        let signedIn: Nurse
    }

    private enum Sheet: Identifiable {
        case edit(Treatment)
        case schedule(Treatment, nurses: [Nurse], signedIn: Nurse)
        case care(Care, nurses: [Nurse])

        var id: String {
            switch self {
            case .edit: "edit"
            case .schedule: "schedule"
            case .care(let care, _): care.id.uuidString
            }
        }
    }

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var sheet: Sheet?

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [id] api, token in
                let treatment = try await api.treatment(id, token: token)
                let from = Calendar.current.startOfDay(for: .now)
                let end = Calendar.current.date(byAdding: .day, value: 60, to: from) ?? from
                return Details(
                    treatment: treatment,
                    cares: try await api.cares(from: from, until: end, treatment: id, token: token),
                    nurses: try await api.nurses(token: token),
                    signedIn: try await api.me(token: token)
                )
            }
        } content: { details in
            list(details)
        }
        .navigationTitle("Treatment")
        .navigationBarTitleDisplayMode(.inline)
        .sheet(item: $sheet) {
            changes += 1
        } content: { sheet in
            switch sheet {
            case .edit(let treatment):
                TreatmentForm(patientID: treatment.patientId, treatment: treatment)
            case let .schedule(treatment, nurses, signedIn):
                ScheduleCaresForm(treatment: treatment, nurses: nurses, signedIn: signedIn)
            case let .care(care, nurses):
                CareForm(care: care, nurses: nurses)
            }
        }
    }

    private func list(_ details: Details) -> some View {
        let plan = details.treatment.plan
        return List {
            Section {
                Label(plan.type.name, systemImage: plan.type.symbol).font(.headline)
                Text(plan.action)
                LabeledContent("Dates", value: plan.period)
                LabeledContent("Each care lasts", value: Duration.seconds(plan.durationMinutes * 60)
                    .formatted(.units(allowed: [.hours, .minutes], width: .abbreviated)))
                if let rhythm = plan.rhythm {
                    LabeledContent("Rhythm", value: rhythm)
                }
                Button("Edit treatment") { sheet = .edit(details.treatment) }
            }
            Section {
                ForEach(details.cares) { care in
                    Button {
                        sheet = .care(care, nurses: details.nurses)
                    } label: {
                        CareRow(
                            care: care,
                            day: care.startsAt,
                            nurse: details.nurses.first { $0.id == care.nurseId },
                            showsDate: true
                        )
                    }
                    .tint(.primary)
                }
                Button("Schedule cares", systemImage: "calendar.badge.plus") {
                    sheet = .schedule(details.treatment, nurses: details.nurses, signedIn: details.signedIn)
                }
            } header: {
                Text("Coming cares")
            } footer: {
                if details.cares.isEmpty {
                    Text("No cares scheduled in the next 60 days.")
                }
            }
        }
    }
}
