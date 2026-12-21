import SwiftUI

struct RootView: View {
    @Environment(SessionStore.self) private var session

    var body: some View {
        if session.isSignedIn {
            TabView {
                Tab("Schedule", systemImage: "calendar") {
                    CalendarView()
                }
                Tab("Patients", systemImage: "person.text.rectangle") {
                    PatientsView()
                }
                Tab("Handover", systemImage: "text.bubble") {
                    HandoverInboxView()
                }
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
