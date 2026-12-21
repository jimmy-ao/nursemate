import SwiftUI

/// A patient's handover notes, newest first.
struct HandoversView: View {
    let patientID: UUID

    private enum Sheet: Identifiable {
        case new
        case correct(HandoverNote)

        var id: String {
            switch self {
            case .new: "new"
            case .correct(let note): note.id.uuidString
            }
        }
    }

    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var sheet: Sheet?
    @State private var errorMessage: String?

    var body: some View {
        RemoteContent(id: changes) {
            try await session.call { [patientID] in try await $0.handovers(of: patientID, token: $1) }
        } content: { notes in
            if notes.isEmpty {
                ContentUnavailableView {
                    Label("No handover notes yet", systemImage: "text.bubble")
                } description: {
                    Text("Leave a note on what was done and what to watch, for the next nurse.")
                } actions: {
                    Button("Write a note") { sheet = .new }
                }
            } else {
                List {
                    if let errorMessage {
                        Text(errorMessage).foregroundStyle(.red)
                    }
                    ForEach(notes) { note in
                        HandoverNoteRow(note: note) { markRead(note) }
                            .swipeActions {
                                if note.correctedById == nil {
                                    Button("Correct", systemImage: "pencil") { sheet = .correct(note) }
                                }
                            }
                            .contextMenu {
                                if note.correctedById == nil {
                                    Button("Correct", systemImage: "pencil") { sheet = .correct(note) }
                                }
                            }
                    }
                }
            }
        }
        .navigationTitle("Handover notes")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Button("Write a note", systemImage: "square.and.pencil") { sheet = .new }
        }
        .sheet(item: $sheet) {
            changes += 1
        } content: { sheet in
            switch sheet {
            case .new: HandoverForm(patientID: patientID, correcting: nil)
            case .correct(let note): HandoverForm(patientID: patientID, correcting: note)
            }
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
