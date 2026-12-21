import SwiftUI

struct ProfileView: View {
    @Environment(SessionStore.self) private var session
    @State private var changes = 0
    @State private var editing: Nurse?

    var body: some View {
        NavigationStack {
            RemoteContent(id: changes) {
                try await session.call { try await $0.me(token: $1) }
            } content: { nurse in
                List {
                    Section {
                        Text(nurse.fullName).font(.title2.bold())
                    }
                    NurseDetails(nurse: nurse)
                    Section {
                        Button("Edit profile", systemImage: "pencil") { editing = nurse }
                    }
                    Section {
                        NavigationLink("Delete account") {
                            DeleteAccountView()
                        }
                        .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Profile")
            .sheet(item: $editing) { nurse in
                ProfileForm(nurse: nurse) { changes += 1 }
            }
            .toolbar {
                Button("Sign out") {
                    Task { await session.signOut() }
                }
            }
        }
    }
}
