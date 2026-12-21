import SwiftUI

struct HandoverNoteRow: View {
    let note: HandoverNote
    /// Shown in the inbox, where notes of several patients are listed together.
    var showsPatient = false
    let markRead: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                if !note.read {
                    Circle()
                        .fill(Color.accentColor)
                        .frame(width: 10, height: 10)
                        .accessibilityLabel("Unread")
                }
                if showsPatient {
                    Text(note.patientName).font(.headline)
                }
                if note.priority == .important {
                    Label("Important", systemImage: "exclamationmark.triangle.fill")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.orange)
                }
                Spacer(minLength: 0)
            }
            Text("\(note.authorName), \(note.writtenAt.formatted(.relative(presentation: .named)))")
                .font(.footnote)
                .foregroundStyle(.secondary)
            if note.correctsId != nil {
                Label("Corrects an earlier note", systemImage: "arrow.uturn.backward")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            Text(note.done)
                .strikethrough(note.correctedById != nil)
            if let toWatch = note.toWatch {
                Label {
                    Text("To watch: \(toWatch)")
                } icon: {
                    Image(systemName: "eye")
                }
                .font(.subheadline.weight(.medium))
            }
            if note.correctedById != nil {
                Text("Corrected by a later note.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            if note.read {
                Text("Read by \(note.readBy.count)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                Button("Mark as read", systemImage: "checkmark", action: markRead)
                    .buttonStyle(.bordered)
                    .font(.subheadline)
            }
        }
        .padding(.vertical, 4)
    }
}
