import SwiftUI

/// One practice: its nurses, inviting a colleague, renaming it, taking a
/// nurse out, or leaving it.
struct PracticeView: View {
    let team: Team
    let changed: () -> Void

    @State private var group: PracticeGroup
    @State private var isRenaming = false
    @State private var nurseToRemove: Nurse?

    init(group: PracticeGroup, team: Team, changed: @escaping () -> Void) {
        _group = State(initialValue: group)
        self.team = team
        self.changed = changed
    }

    private var members: [Nurse] {
        group.memberIds.compactMap { id in team.nurses.first { $0.id == id } }
    }

    @Environment(SessionStore.self) private var session
    @Environment(\.dismiss) private var dismiss
    @State private var invite: PracticeInvite?
    @State private var isWorking = false
    @State private var isConfirmingLeave = false
    @State private var errorMessage: String?

    var body: some View {
        List {
            if let errorMessage {
                Section {
                    Label(errorMessage, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                }
            }
            Section("Nurses") {
                ForEach(members) { nurse in
                    if nurse.id == team.myID {
                        LabeledContent(nurse.fullName, value: String(localized: "You"))
                    } else {
                        Text(nurse.fullName)
                            .swipeActions {
                                Button("Remove", role: .destructive) { nurseToRemove = nurse }
                            }
                            .contextMenu {
                                Button("Remove from practice", systemImage: "person.badge.minus", role: .destructive) {
                                    nurseToRemove = nurse
                                }
                            }
                    }
                }
            }
            Section {
                if let invite {
                    InviteCode(invite: invite, practice: group.name)
                } else {
                    Button("Invite a nurse", systemImage: "person.badge.plus", action: createInvite)
                        .disabled(isWorking)
                }
            } footer: {
                Text("""
                The code works once, for 48 hours. Whoever uses it sees this practice’s \
                patients, so give it only to the nurse you mean.
                """)
            }
            Section {
                Button("Leave practice", role: .destructive) { isConfirmingLeave = true }
                    .disabled(isWorking)
            }
        }
        .navigationTitle(group.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Button("Rename") { isRenaming = true }
        }
        .sheet(isPresented: $isRenaming) {
            RenamePracticeForm(group: group) { renamed in
                group = renamed
                changed()
            }
        }
        .confirmationDialog(
            removalQuestion,
            isPresented: Binding(get: { nurseToRemove != nil }, set: { if !$0 { nurseToRemove = nil } }),
            titleVisibility: .visible,
            presenting: nurseToRemove
        ) { nurse in
            Button("Remove from practice", role: .destructive) { remove(nurse) }
        }
        .confirmationDialog(
            "Leave \(group.name)? You will no longer see its patients.",
            isPresented: $isConfirmingLeave,
            titleVisibility: .visible
        ) {
            Button("Leave practice", role: .destructive, action: leave)
        }
    }

    private func createInvite() {
        run {
            let groupID = group.id
            invite = try await session.call { try await $0.invite(to: groupID, token: $1) }
        }
    }

    private var removalQuestion: String {
        guard let nurseToRemove else { return "" }
        let name = nurseToRemove.fullName
        return String(localized: "Remove \(name) from \(group.name)? They will no longer see its patients.")
    }

    private func remove(_ nurse: Nurse) {
        run {
            let groupID = group.id
            let nurseID = nurse.id
            try await session.call { try await $0.remove(nurseID, from: groupID, token: $1) }
            group = PracticeGroup(id: group.id, name: group.name, memberIds: group.memberIds.filter { $0 != nurseID })
            changed()
        }
    }

    private func leave() {
        run {
            let groupID = group.id
            try await session.call { try await $0.leave(groupID, token: $1) }
            changed()
            dismiss()
        }
    }

    private func run(_ work: @escaping () async throws -> Void) {
        isWorking = true
        Task {
            do {
                try await work()
                errorMessage = nil
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
            }
            isWorking = false
        }
    }
}

private struct RenamePracticeForm: View {
    let group: PracticeGroup
    let renamed: (PracticeGroup) -> Void

    @Environment(SessionStore.self) private var session
    @State private var name: String

    init(group: PracticeGroup, renamed: @escaping (PracticeGroup) -> Void) {
        self.group = group
        self.renamed = renamed
        _name = State(initialValue: group.name)
    }

    var body: some View {
        EditSheet(title: "Rename practice", canSave: !name.trimmingCharacters(in: .whitespaces).isEmpty) {
            let groupID = group.id
            let name = name
            let group = try await session.call { try await $0.rename(groupID, to: name, token: $1) }
            renamed(group)
        } content: {
            LabeledField("Name", text: $name)
        }
    }
}

private struct InviteCode: View {
    let invite: PracticeInvite
    let practice: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(invite.code)
                .font(.largeTitle.monospaced().bold())
                .textSelection(.enabled)
                .accessibilityLabel(Text(invite.code.map(String.init).joined(separator: " ")))
            Text("Valid until \(invite.expiresAt.formatted(date: .abbreviated, time: .shortened))")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        ShareLink(
            item: String(localized: "Join \(practice) on NurseMate with this code: \(invite.code)"),
            preview: SharePreview("NurseMate")
        ) {
            Label("Send the code", systemImage: "square.and.arrow.up")
        }
    }
}
