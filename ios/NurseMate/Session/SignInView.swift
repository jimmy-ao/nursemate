import SwiftUI

struct SignInView: View {
    @Environment(SessionStore.self) private var session
    @State private var email = ""
    @State private var password = ""
    @State private var errorMessage: String?
    @State private var isSigningIn = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Email", text: $email)
                        .textContentType(.username)
                        .keyboardType(.emailAddress)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    SecureField("Password", text: $password)
                        .textContentType(.password)
                        .onSubmit(signIn)
                } footer: {
                    if let errorMessage {
                        Label(errorMessage, systemImage: "exclamationmark.triangle")
                            .foregroundStyle(.red)
                    }
                }
                Section {
                    Button(action: signIn) {
                        if isSigningIn {
                            ProgressView().frame(maxWidth: .infinity)
                        } else {
                            Text("Sign in").frame(maxWidth: .infinity)
                        }
                    }
                    .disabled(!canSignIn)
                } footer: {
                    Text("Demo version: do not enter any real patient data.")
                }
            }
            .navigationTitle("NurseMate")
        }
    }

    private var canSignIn: Bool {
        !email.isEmpty && !password.isEmpty && !isSigningIn
    }

    private func signIn() {
        guard canSignIn else { return }
        isSigningIn = true
        errorMessage = nil
        Task {
            do {
                try await session.signIn(email: email, password: password)
            } catch {
                let message = (error as? APIError ?? .unexpected).localizedDescription
                errorMessage = message
                AccessibilityNotification.Announcement(message).post()
            }
            isSigningIn = false
        }
    }
}
