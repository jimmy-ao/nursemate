import SwiftUI

struct TeamView: View {
    @Environment(SessionStore.self) private var session

    var body: some View {
        NavigationStack {
            RemoteContent {
                try await session.call { try await $0.nurses(token: $1) }
            } content: { nurses in
                List(nurses) { nurse in
                    NavigationLink(value: nurse) {
                        VStack(alignment: .leading) {
                            Text(nurse.fullName)
                            if let city = nurse.location.city {
                                Text(city)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
            .navigationTitle("Team")
            .navigationDestination(for: Nurse.self) { nurse in
                List { NurseDetails(nurse: nurse) }
                    .navigationTitle(nurse.fullName)
                    .navigationBarTitleDisplayMode(.inline)
            }
        }
    }
}
