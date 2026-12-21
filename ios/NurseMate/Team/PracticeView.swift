import SwiftUI

/// One practice: invite a colleague, or leave it.
struct PracticeView: View {
    let group: PracticeGroup
    let changed: () -> Void

    @Environment(SessionStore.self) private var session
    @Environment(\.dismiss) private var dismiss
    @State private var invite: PracticeInvite?
    @State private var isWorking = false
    @State private var isConfirmingLeave = false
    @State private var errorMessage: String?

    var body: some View {
        List {
            Section {
                LabeledContent("Nurses", value: "\(group.memberIds.count)")
            }
            if let errorMessage {
                Section {
                    Label(errorMessage, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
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
