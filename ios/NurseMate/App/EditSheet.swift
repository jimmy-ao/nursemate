import SwiftUI

/// A form in a sheet, with Cancel and Save. Stays open and explains itself if
/// saving fails, so nothing typed is lost.
struct EditSheet<Content: View>: View {
    let title: LocalizedStringKey
    let canSave: Bool
    let save: () async throws -> Void
    @ViewBuilder let content: Content

    @Environment(\.dismiss) private var dismiss
    @State private var isSaving = false
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            Form {
                if let errorMessage {
                    Label(errorMessage, systemImage: "exclamationmark.triangle")
                        .foregroundStyle(.red)
                }
                content
            }
            .disabled(isSaving)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }.disabled(isSaving)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save", action: submit).disabled(!canSave || isSaving)
                }
            }
        }
        .interactiveDismissDisabled()
    }

    private func submit() {
        isSaving = true
        Task {
            do {
                try await save()
                dismiss()
            } catch {
                let message = (error as? APIError ?? .unexpected).localizedDescription
                errorMessage = message
                AccessibilityNotification.Announcement(message).post()
            }
            isSaving = false
        }
    }
}

/// A text field whose label stays visible once it is filled in.
struct LabeledField: View {
    let label: LocalizedStringKey
    @Binding var text: String
    let axis: Axis

    /// Use the vertical axis for text that can run over several lines.
    init(_ label: LocalizedStringKey, text: Binding<String>, axis: Axis = .horizontal) {
        self.label = label
        _text = text
        self.axis = axis
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.caption)
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            TextField("", text: $text, axis: axis)
                .accessibilityLabel(label)
        }
    }
}

/// A date that can be left out.
struct OptionalDateField: View {
    let label: LocalizedStringKey
    @Binding var date: CalendarDate?

    init(_ label: LocalizedStringKey, date: Binding<CalendarDate?>) {
        self.label = label
        _date = date
    }

    var body: some View {
        Toggle(label, isOn: Binding(
            get: { date != nil },
            set: { date = $0 ? CalendarDate(.now) : nil }
        ))
        if let date {
            DatePicker(
                label,
                selection: Binding(get: { date.date }, set: { self.date = CalendarDate($0) }),
                displayedComponents: .date
            )
            .labelsHidden()
        }
    }
}
