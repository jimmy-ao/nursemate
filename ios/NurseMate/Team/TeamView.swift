import SwiftUI

struct TeamView: View {
    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var sheet: Sheet?

    private enum Sheet: String, Identifiable {
        case join, create
        var id: String { rawValue }
    }

    var body: some View {
        NavigationStack {
            RemoteContent(id: changes) {
                try await session.call { api, token in
                    async let nurses = api.nurses(token: token)
                    async let groups = api.groups(token: token)
                    return try await (nurses, groups)
                }
            } content: { nurses, groups in
                List {
                    Section("Nurses") {
                        ForEach(nurses) { nurse in
                            NavigationLink(value: nurse) {
                                VStack(alignment: .leading) {
                                    Text(nurse.fullName)
                                    if let city = nurse.location.city {
                                        Text(city)
                                            .font(.subheadline)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }
                    }
                    Section {
                        ForEach(groups) { group in
                            NavigationLink(value: group) {
                                LabeledContent(group.name, value: "\(group.memberIds.count)")
                                    .accessibilityValue(Text("\(group.memberIds.count) nurses"))
                            }
                        }
                    } header: {
                        Text("Practices")
                    } footer: {
                        if groups.isEmpty {
                            Text("Start a practice, or join one with a code from a colleague.")
                        }
                    }
                }
            }
            .navigationTitle("Team")
            .navigationDestination(for: Nurse.self) { nurse in
                List { NurseDetails(nurse: nurse) }
                    .navigationTitle(nurse.fullName)
                    .navigationBarTitleDisplayMode(.inline)
            }
            .navigationDestination(for: PracticeGroup.self) { group in
                PracticeView(group: group) { changes += 1 }
            }
            .toolbar {
                Menu("Add", systemImage: "plus") {
                    Button("Join a practice", systemImage: "person.badge.key") { sheet = .join }
                    Button("Start a practice", systemImage: "building.2") { sheet = .create }
                }
            }
            .sheet(item: $sheet) {
                changes += 1
            } content: { sheet in
                switch sheet {
                case .join: JoinPracticeForm()
                case .create: NewPracticeForm()
                }
            }
        }
    }
}

private struct JoinPracticeForm: View {
    @Environment(SessionStore.self) private var session
    @State private var code = ""

    var body: some View {
        EditSheet(title: "Join a practice", canSave: code.count(where: \.isASCIIAlphanumeric) >= 10) {
            let code = code
            _ = try await session.call { try await $0.join(code: code, token: $1) }
        } content: {
            Section {
                TextField("Code", text: $code)
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                    .font(.title3.monospaced())
            } footer: {
                Text("Ask a nurse of the practice for a code. You will see its patients once you join.")
            }
        }
    }
}

private struct NewPracticeForm: View {
    @Environment(SessionStore.self) private var session
    @State private var name = ""

    var body: some View {
        EditSheet(title: "Start a practice", canSave: !name.trimmingCharacters(in: .whitespaces).isEmpty) {
            let name = name
            _ = try await session.call { try await $0.createGroup(named: name, token: $1) }
        } content: {
            Section {
                LabeledField("Name", text: $name)
            } footer: {
                Text("You can then invite the nurses you share patients with.")
            }
        }
    }
}
