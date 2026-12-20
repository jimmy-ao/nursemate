import SwiftUI

struct ProfileView: View {
    @Environment(SessionStore.self) private var session

    var body: some View {
        NavigationStack {
            RemoteContent(load: session.me) { nurse in
                List {
                    Section {
                        Text(nurse.fullName).font(.title2.bold())
                    }
                    NurseDetails(nurse: nurse)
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
