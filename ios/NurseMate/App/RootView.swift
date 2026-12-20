import SwiftUI

struct RootView: View {
    @Environment(SessionStore.self) private var session

    var body: some View {
        if session.isSignedIn {
            TabView {
                Tab("Team", systemImage: "person.2") {
                    TeamView()
                }
                Tab("Profile", systemImage: "person.crop.circle") {
                    ProfileView()
                }
            }
        } else {
            SignInView()
        }
    }
}
