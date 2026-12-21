import SwiftUI

/// Explains what deleting the account does, then asks once more.
struct DeleteAccountView: View {
    @Environment(SessionStore.self) private var session
    @State private var isConfirming = false
    @State private var isDeleting = false
    @State private var errorMessage: String?

    var body: some View {
        List {
            Section {
                Label(
                    "Your name, contact details and sign-in are erased.",
                    systemImage: "person.crop.circle.badge.xmark"
                )
                Label(
                    "You leave every practice and are signed out on all devices.",
                    systemImage: "rectangle.portrait.and.arrow.right"
                )
                Label(
                    """
                    The care you gave stays in your patients’ records, marked as given by \
                    a former nurse, as the care record must stay complete.
                    """,
                    systemImage: "doc.text"
                )
            } header: {
                Text("What happens")
            } footer: {
                Text("""
                Before you delete it, give your planned cares to another nurse. If you \
                are the only nurse of a practice, add a nurse or archive its patients.
                """)
            }
            if let errorMessage {
                Section {
                    Label(errorMessage, systemImage: "exclamationmark.triangle")
                        .foregroundStyle(.red)
                }
            }
            Section {
                Button(role: .destructive) {
                    isConfirming = true
                } label: {
                    if isDeleting {
                        ProgressView()
                    } else {
                        Text("Delete my account")
                    }
                }
                .disabled(isDeleting)
            }
        }
        .navigationTitle("Delete account")
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog(
            "Delete your account? This can’t be undone.",
            isPresented: $isConfirming,
            titleVisibility: .visible
        ) {
            Button("Delete account", role: .destructive, action: delete)
        }
    }

    private func delete() {
        isDeleting = true
        Task {
            do {
                try await session.deleteAccount()
            } catch {
                errorMessage = (error as? APIError ?? .unexpected).localizedDescription
                isDeleting = false
            }
        }
    }
}
