import SwiftUI

/// One page's photo, loaded through a short-lived link and kept in memory only.
struct PagePhotoView: View {
    let pageID: UUID
    let title: String

    @Environment(SessionStore.self) private var session

    var body: some View {
        RemoteContent {
            let data = try await session.call { [pageID] in try await $0.pagePhoto(pageID, token: $1) }
            guard let image = UIImage(data: data) else { throw APIError.unexpected }
            return image
        } content: { image in
            ScrollView([.horizontal, .vertical]) {
                Image(uiImage: image)
                    .resizable()
                    .scaledToFit()
                    .containerRelativeFrame(.horizontal)
                    .accessibilityLabel("Photo of the prescription")
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
    }
}
