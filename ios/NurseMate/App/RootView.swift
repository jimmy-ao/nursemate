import SwiftUI

struct RootView: View {
    @Environment(SessionStore.self) private var session
    @Environment(\.scenePhase) private var scenePhase

    /// How often the badge is checked while the app is open.
    private static let badgeInterval: Duration = .seconds(60)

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
                .badge(session.unreadHandovers)
                .accessibilityValue(Text("\(session.unreadHandovers) unread notes"))
                Tab("Team", systemImage: "person.2") {
                    TeamView()
                }
                Tab("Profile", systemImage: "person.crop.circle") {
                    ProfileView()
                }
            }
            .task(id: scenePhase) {
                guard scenePhase == .active else { return }
                while !Task.isCancelled {
                    await session.refreshUnreadHandovers()
                    try? await Task.sleep(for: Self.badgeInterval)
                }
            }
        } else {
            SignInView()
        }
    }
}
