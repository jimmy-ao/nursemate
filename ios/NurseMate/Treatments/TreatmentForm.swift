import SwiftUI

struct TreatmentForm: View {
    private let patientID: UUID
    private let treatment: Treatment?

    @Environment(SessionStore.self) private var session
    @State private var plan: TreatmentPlan
    @State private var repeats: Bool
    @State private var times: [Date]
    @State private var everyDays: Int
    @State private var prescriptions: [Prescription] = []

    /// Pass nil to add a treatment.
    init(patientID: UUID, treatment: Treatment?) {
        self.patientID = patientID
        self.treatment = treatment
        let plan = treatment?.plan ?? TreatmentPlan(
            type: .injection, action: "", durationMinutes: 15, startDate: CalendarDate(.now)
        )
        _plan = State(initialValue: plan)
        _repeats = State(initialValue: treatment == nil || plan.recurrence != nil)
        let times = plan.recurrence?.times.compactMap(Self.date(from:)) ?? []
        _times = State(initialValue: times.isEmpty ? [Self.date(from: "08:00") ?? .now] : times)
        _everyDays = State(initialValue: plan.recurrence?.everyDays ?? 1)
    }

    var body: some View {
        EditSheet(
            title: treatment == nil ? "Add treatment" : "Edit treatment",
            canSave: !plan.action.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            save: save
        ) {
            Section {
                Picker("Type", selection: $plan.type) {
                    ForEach(TreatmentType.allCases) { Label($0.name, systemImage: $0.symbol).tag($0) }
                }
                LabeledField("Action to perform", text: $plan.action, axis: .vertical)
                Stepper(value: $plan.durationMinutes, in: 5...1_440, step: 5) {
                    LabeledContent("Each care lasts", value: Duration.seconds(plan.durationMinutes * 60)
                        .formatted(.units(allowed: [.hours, .minutes], width: .abbreviated)))
                }
            } footer: {
                Text("As written on the prescription. Demo version: do not enter any real patient data.")
            }
            if !prescriptions.isEmpty {
                Picker("Prescription", selection: $plan.prescriptionId) {
                    Text("Not linked").tag(UUID?.none)
                    ForEach(prescriptions) { Text($0.title).tag(Optional($0.id)) }
                }
            }
            Section("Dates") {
                DatePicker(
                    "Start",
                    selection: Binding(get: { plan.startDate.date }, set: { plan.startDate = CalendarDate($0) }),
                    displayedComponents: .date
                )
                OptionalDateField("Planned end", date: $plan.endDate)
            }
            rhythm
        }
        .task {
            let patientID = patientID
            prescriptions = (try? await session.call { try await $0.prescriptions(of: patientID, token: $1) }) ?? []
        }
    }

    private var rhythm: some View {
        Section {
            Toggle("Repeats", isOn: $repeats)
            if repeats {
                Stepper(value: $everyDays, in: 1...365) {
                    Text(everyDays == 1 ? "Every day" : "Every \(everyDays) days")
                }
                ForEach(times.indices, id: \.self) { index in
                    DatePicker("Time \(index + 1)", selection: $times[index], displayedComponents: .hourAndMinute)
                }
                .onDelete { times.remove(atOffsets: $0) }
                if times.count < 24 {
                    Button("Add a time", systemImage: "plus") {
                        times.append(times.last?.addingTimeInterval(4 * 3_600) ?? .now)
                    }
                }
            }
        } footer: {
            Text("Used to propose cares when you schedule them.")
        }
    }

    private func save() async throws {
        var plan = plan
        plan.action = plan.action.trimmingCharacters(in: .whitespacesAndNewlines)
        let times = Set(times.map(Self.time(of:))).sorted()
        plan.recurrence = repeats && !times.isEmpty ? Recurrence(times: times, everyDays: everyDays) : nil
        let patientID = patientID
        if let treatment {
            let update = TreatmentUpdate(version: treatment.version, plan: plan)
            try await session.call { try await $0.updateTreatment(treatment.id, update, token: $1) }
        } else {
            try await session.call { try await $0.addTreatment(plan, to: patientID, token: $1) }
        }
    }

    private static func date(from time: String) -> Date? {
        let parts = time.split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2 else { return nil }
        return Calendar.current.date(bySettingHour: parts[0], minute: parts[1], second: 0, of: .now)
    }

    private static func time(of date: Date) -> String {
        let parts = Calendar.current.dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    }
}
