import SwiftUI

struct ProfileView: View {
    @Environment(SessionStore.self) private var session

    var body: some View {
        NavigationStack {
            RemoteContent {
                try await session.call { try await $0.me(token: $1) }
            } content: { nurse in
                List {
                    Section {
                        Text(nurse.fullName).font(.title2.bold())
                    }
                    NurseDetails(nurse: nurse)
                    Section {
                        NavigationLink("Delete account") {
                            DeleteAccountView()
                        }
                        .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Profile")
            .toolbar {
                Button("Sign out") {
                    Task { await session.signOut() }
                }
            }
        }
    }
}
