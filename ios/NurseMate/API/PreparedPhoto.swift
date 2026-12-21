import UIKit

/// A photo ready to upload: re-drawn as a JPEG, which leaves out its location
/// and every other piece of metadata, and small enough for the 10 MB limit.
struct PreparedPhoto: Sendable {
    static let contentType = "image/jpeg"
    static let maxBytes = 10 * 1024 * 1024
    /// Long side, in pixels. Enough to read a prescription.
    static let maxSide: CGFloat = 3_000

    let data: Data

    init?(image: UIImage) {
        let scale = min(1, Self.maxSide / max(image.size.width, image.size.height))
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let drawn = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            image.draw(in: CGRect(origin: .zero, size: size))
        }
        for quality in [0.8, 0.6, 0.4] {
            if let data = drawn.jpegData(compressionQuality: quality), data.count <= Self.maxBytes {
                self.data = data
                return
            }
        }
        return nil
    }

    init?(data: Data) {
        guard let image = UIImage(data: data) else { return nil }
        self.init(image: image)
    }
}
