import SwiftUI

/// Schedules the cares of a treatment: from its rhythm over a period, or one at a time.
struct ScheduleCaresForm: View {
    let treatment: Treatment
    let nurses: [Nurse]

    @Environment(SessionStore.self) private var session
    @State private var nurseID: UUID
    @State private var from: Date
    @State private var through: Date
    @State private var startsAt: Date
    @State private var endsAt: Date

    private static let maximum = 200

    init(treatment: Treatment, nurses: [Nurse], signedIn: Nurse) {
        self.treatment = treatment
        self.nurses = nurses
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: .now)
        let from = max(today, calendar.startOfDay(for: treatment.plan.startDate.date))
        let twoWeeks = calendar.date(byAdding: .day, value: 13, to: from) ?? from
        _nurseID = State(initialValue: signedIn.id)
        _from = State(initialValue: from)
        _through = State(initialValue: min(twoWeeks, treatment.plan.endDate?.date ?? twoWeeks))
        let start = calendar.date(bySettingHour: 8, minute: 0, second: 0, of: from) ?? from
        _startsAt = State(initialValue: start)
        _endsAt = State(initialValue: start.addingTimeInterval(TimeInterval(treatment.plan.durationMinutes * 60)))
    }

    private var cares: [NewCare] {
        if treatment.plan.recurrence == nil {
            return endsAt > startsAt ? [NewCare(startsAt: startsAt, endsAt: endsAt, nurseId: nurseID)] : []
        }
        return NewCare.proposed(for: treatment, from: from, through: through, nurse: nurseID)
    }

    var body: some View {
        let cares = cares
        EditSheet(
            title: "Schedule cares",
            canSave: (1...Self.maximum).contains(cares.count),
            save: save
        ) {
            Picker("Nurse", selection: $nurseID) {
                ForEach(nurses) { Text($0.fullName).tag($0.id) }
            }
            if treatment.plan.recurrence == nil {
                Section {
                    DatePicker("Start", selection: $startsAt, in: dates)
                    DatePicker("End", selection: $endsAt, in: startsAt..., displayedComponents: [.date, .hourAndMinute])
                } footer: {
                    Text("A care can last several days, such as a continuous infusion.")
                }
            } else {
                Section {
                    DatePicker("From", selection: $from, in: dates, displayedComponents: .date)
                    DatePicker("Through", selection: $through, in: from..., displayedComponents: .date)
                } footer: {
                    summary(cares)
                }
            }
        }
    }

    /// The days the treatment covers.
    private var dates: ClosedRange<Date> {
        let calendar = Calendar.current
        let start = calendar.startOfDay(for: treatment.plan.startDate.date)
        let end = treatment.plan.endDate.flatMap {
            calendar.date(bySettingHour: 23, minute: 59, second: 0, of: $0.date)
        } ?? .distantFuture
        return start...end
    }

    @ViewBuilder
    private func summary(_ cares: [NewCare]) -> some View {
        if let rhythm = treatment.plan.rhythm {
            if cares.count > Self.maximum {
                Text("\(cares.count) cares: schedule \(Self.maximum) at most at once.").foregroundStyle(.red)
            } else {
                Text("\(rhythm): \(cares.count) cares.")
            }
        }
    }

    private func save() async throws {
        let cares = cares
        let id = treatment.id
        try await session.call { try await $0.scheduleCares(cares, for: id, token: $1) }
    }
}
