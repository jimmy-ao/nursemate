import ImageIO
import UIKit
import XCTest
@testable import NurseMate

final class PrescriptionTests: XCTestCase {
    /// A JPEG with a GPS position, as a phone camera might write it.
    private func photoWithLocation() throws -> Data {
        let image = UIGraphicsImageRenderer(size: CGSize(width: 4_000, height: 3_000)).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 4_000, height: 3_000))
        }
        let data = NSMutableData()
        let destination = try XCTUnwrap(CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil))
        let gps: [CFString: Any] = [kCGImagePropertyGPSLatitude: 48.85, kCGImagePropertyGPSLongitude: 2.35]
        CGImageDestinationAddImage(
            destination, try XCTUnwrap(image.cgImage), [kCGImagePropertyGPSDictionary: gps] as CFDictionary
        )
        XCTAssertTrue(CGImageDestinationFinalize(destination))
        return data as Data
    }

    private func properties(_ data: Data) throws -> [CFString: Any] {
        let source = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
        return try XCTUnwrap(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
    }

    func testPhotosLoseTheirLocationAndAreResized() throws {
        let original = try photoWithLocation()
        XCTAssertNotNil(try properties(original)[kCGImagePropertyGPSDictionary])

        let prepared = try XCTUnwrap(PreparedPhoto(data: original))
        let result = try properties(prepared.data)
        XCTAssertNil(result[kCGImagePropertyGPSDictionary])
        XCTAssertEqual(result[kCGImagePropertyPixelWidth] as? Int, 3_000)
        XCTAssertLessThanOrEqual(prepared.data.count, PreparedPhoto.maxBytes)
        XCTAssertTrue(prepared.data.starts(with: [0xFF, 0xD8, 0xFF]))
    }

    func testNotAPhotoIsRefused() {
        XCTAssertNil(PreparedPhoto(data: Data("%PDF-1.7".utf8)))
    }

    func testStorageLinksCarryNoToken() async throws {
        let transport = StubTransport(200, "")
        let client = APIClient(baseURL: try XCTUnwrap(URL(string: "https://api.example.com")), transport: transport)
        let link = try XCTUnwrap(URL(string: "https://storage.example.com/x?sig=1"))
        try await client.sendToStorage(URLRequest(url: link))
        let request = await transport.requests.last
        XCTAssertNil(request?.value(forHTTPHeaderField: "Authorization"))
    }
}
