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
    @State private var filter = CareFilter()
    /// The patients of the week loaded last, for the filter menu.
    @State private var patients: [Care.Patient] = []
    @State private var cities: [String] = []
    /// Today's visits, when the signed-in nurse's week includes today.
    @State private var round: Round?
    @State private var isShowingRound = false

    var body: some View {
        NavigationStack {
            RemoteContent(id: [AnyHashable(scope), AnyHashable(weekStart), AnyHashable(changes)]) {
                try await load()
            } content: { week in
                list(week)
            }
            .navigationTitle(scope == .mine ? "My cares" : "Group calendar")
            .safeAreaInset(edge: .top) { header }
            .toolbar {
                if scope == .group {
                    filterMenu
                } else if round != nil {
                    Button("Today’s round", systemImage: "car") { isShowingRound = true }
                }
            }
            .sheet(isPresented: $isShowingRound) {
                if let round { RoundView(round: round) }
            }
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
            if scope == .group, filter.isActive {
                HStack {
                    Text(filterSummary).font(.footnote).foregroundStyle(.secondary)
                    Spacer()
                    Button("Show all") { filter = CareFilter() }.font(.footnote)
                }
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
        patients = CareFilter.patients(in: week.cares)
        cities = CareFilter.cities(in: week.cares)
        let weekRange = from..<end
        round = scope == .mine && weekRange.contains(.now) ? Round(cares: week.cares, on: .now) : nil
        return week
    }

    private func list(_ week: Week) -> some View {
        List {
            let cares = scope == .group ? filter.apply(to: week.cares) : week.cares
            ForEach(Care.days(of: cares, from: weekStart, count: 7), id: \.day) { day, cares in
                Section {
                    if cares.isEmpty {
                        Text("No care").foregroundStyle(.secondary)
                    }
                    ForEach(cares) { care in
                        Button { editing = care } label: {
                            CareRow(
                                care: care,
                                day: day,
                                nurse: scope == .group ? week.nurses.first { $0.id == care.nurseId } : nil,
                                tint: scope == .group
                                    ? NursePalette.color(for: care.nurseId, in: week.nurses) : .accentColor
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

    private var filterMenu: some View {
        Menu {
            Picker("Nurse", selection: $filter.nurseID) {
                Text("All nurses").tag(UUID?.none)
                ForEach(nurses) { Text($0.fullName).tag(Optional($0.id)) }
            }
            .pickerStyle(.menu)
            Picker("Patient", selection: $filter.patientID) {
                Text("All patients").tag(UUID?.none)
                ForEach(patients, id: \.id) { Text($0.fullName).tag(Optional($0.id)) }
            }
            .pickerStyle(.menu)
            Picker("Town", selection: $filter.city) {
                Text("All towns").tag(String?.none)
                ForEach(cities, id: \.self) { Text($0).tag(Optional($0)) }
            }
            .pickerStyle(.menu)
            if filter.isActive {
                Button("Show all", systemImage: "xmark.circle") { filter = CareFilter() }
            }
        } label: {
            Label(
                "Filter",
                systemImage: filter.isActive
                    ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease.circle"
            )
        }
        .accessibilityValue(filter.isActive ? Text(filterSummary) : Text("All cares"))
    }

    private var filterSummary: String {
        let nurse = filter.nurseID.flatMap { id in nurses.first { $0.id == id }?.fullName }
        let patient = filter.patientID.flatMap { id in patients.first { $0.id == id }?.fullName }
        return [nurse, patient, filter.city].compactMap(\.self).joined(separator: " · ")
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
