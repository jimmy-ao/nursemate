import SwiftUI

/// The week's cares: the signed-in nurse's own, or the whole group's.
struct CalendarView: View {
    private enum Scope: String, CaseIterable, Identifiable {
        case mine
        case group

        var id: Self { self }

        var name: LocalizedStringKey {
            switch self {
            case .mine: "Mine"
            case .group: "Group"
            }
        }
    }

    private struct Week: Sendable {
        let cares: [Care]
        let nurses: [Nurse]
    }

    @Environment(SessionStore.self) private var session
    @State private var scope = Scope.mine
    @State private var weekStart = Self.startOfWeek(.now)
    @State private var changes = 0
    @State private var editing: Care?
    @State private var nurses: [Nurse] = []

    var body: some View {
        NavigationStack {
            RemoteContent(id: [AnyHashable(scope), AnyHashable(weekStart), AnyHashable(changes)]) {
                try await load()
            } content: { week in
                list(week)
            }
            .navigationTitle(scope == .mine ? "My cares" : "Group calendar")
            .safeAreaInset(edge: .top) { header }
            .sheet(item: $editing) {
                changes += 1
            } content: { care in
                CareForm(care: care, nurses: nurses)
            }
        }
    }

    private var header: some View {
        VStack(spacing: 8) {
            Picker("Calendar", selection: $scope) {
                ForEach(Scope.allCases) { Text($0.name).tag($0) }
            }
            .pickerStyle(.segmented)
            HStack {
                Button("Previous week", systemImage: "chevron.left") { move(by: -1) }
                    .labelStyle(.iconOnly)
                Spacer()
                Text(weekTitle).font(.subheadline.weight(.semibold))
                Spacer()
                Button("Next week", systemImage: "chevron.right") { move(by: 1) }
                    .labelStyle(.iconOnly)
            }
            if weekStart != Self.startOfWeek(.now) {
                Button("This week") { weekStart = Self.startOfWeek(.now) }.font(.footnote)
            }
        }
        .padding(.horizontal)
        .padding(.bottom, 8)
        .background(.bar)
    }

    private func load() async throws -> Week {
        let scope = scope
        let from = weekStart
        let end = Calendar.current.date(byAdding: .day, value: 7, to: from) ?? from
        let week = try await session.call { api, token in
            let nurses = try await api.nurses(token: token)
            let nurse = scope == .mine ? try await api.me(token: token).id : nil
            return Week(cares: try await api.cares(from: from, until: end, nurse: nurse, token: token), nurses: nurses)
        }
        nurses = week.nurses
        return week
    }

    private func list(_ week: Week) -> some View {
        List {
            ForEach(Care.days(of: week.cares, from: weekStart, count: 7), id: \.day) { day, cares in
                Section {
                    if cares.isEmpty {
                        Text("No care").foregroundStyle(.secondary)
                    }
                    ForEach(cares) { care in
                        Button { editing = care } label: {
                            CareRow(
                                care: care,
                                day: day,
                                nurse: scope == .group ? week.nurses.first { $0.id == care.nurseId } : nil
                            )
                        }
                        .tint(.primary)
                    }
                } header: {
                    dayTitle(day)
                }
            }
        }
    }

    private func dayTitle(_ day: Date) -> some View {
        HStack {
            Text(day.formatted(.dateTime.weekday(.wide).day().month(.wide)))
            if Calendar.current.isDateInToday(day) {
                Text("Today").foregroundStyle(.tint)
            }
        }
    }

    private var weekTitle: String {
        let end = Calendar.current.date(byAdding: .day, value: 6, to: weekStart) ?? weekStart
        return (weekStart..<end).formatted(.interval.day().month(.abbreviated))
    }

    private func move(by weeks: Int) {
        weekStart = Calendar.current.date(byAdding: .weekOfYear, value: weeks, to: weekStart) ?? weekStart
    }

    private static func startOfWeek(_ date: Date) -> Date {
        Calendar.current.dateInterval(of: .weekOfYear, for: date)?.start ?? Calendar.current.startOfDay(for: date)
    }
}
