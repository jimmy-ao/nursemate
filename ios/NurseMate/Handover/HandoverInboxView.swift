import SwiftUI

/// Notes of the practice that the signed-in nurse has not read yet.
struct HandoverInboxView: View {
    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            RemoteContent(id: changes) {
                let notes = try await session.call { try await $0.unreadHandovers(token: $1) }
                await session.refreshUnreadHandovers()
                return notes
            } content: { notes in
                if notes.isEmpty {
                    ContentUnavailableView(
                        "You’re up to date",
                        systemImage: "checkmark.bubble",
                        description: Text("New handover notes from your practice show here.")
                    )
                } else {
                    List {
                        if let errorMessage {
                            Text(errorMessage).foregroundStyle(.red)
                        }
                        ForEach(notes) { note in
                            HandoverNoteRow(note: note, showsPatient: true) { markRead(note) }
                        }
                    }
                }
            }
            .navigationTitle("Handover")
        }
    }

    private func markRead(_ note: HandoverNote) {
        Task {
            do {
                try await session.call { try await $0.markRead(note.id, token: $1) }
                errorMessage = nil
                changes += 1
                await session.refreshUnreadHandovers()
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
            }
        }
    }
}
