import SwiftUI

@main
struct NurseMateApp: App {
    @State private var session = SessionStore(
        api: APIClient(baseURL: .apiBase),
        tokens: KeychainTokenStore()
    )

    private let privacyCover = PrivacyCover()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(session)
        }
    }
}
