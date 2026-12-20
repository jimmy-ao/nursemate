import Foundation
@testable import NurseMate

/// Answers every request with the same response, and remembers the requests.
actor StubTransport: HTTPTransport {
    private(set) var requests: [URLRequest] = []
    private var result: Result<(Int, String), URLError>

    init(_ status: Int, _ body: String = "") {
        result = .success((status, body))
    }

    init(failure: URLError.Code) {
        result = .failure(URLError(failure))
    }

    func respond(_ status: Int, _ body: String = "") {
        result = .success((status, body))
    }

    func data(for request: URLRequest) async throws -> (Data, URLResponse) {
        requests.append(request)
        let (status, body) = try result.get()
        guard let url = request.url,
              let response = HTTPURLResponse(
                  url: url, statusCode: status, httpVersion: nil, headerFields: nil
              )
        else { throw URLError(.badURL) }
        return (Data(body.utf8), response)
    }
}
