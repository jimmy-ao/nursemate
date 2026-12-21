import Foundation

/// Sends one HTTP request. Replaced by a stub in tests.
protocol HTTPTransport: Sendable {
    func data(for request: URLRequest) async throws -> (Data, URLResponse)
}

extension URLSession: HTTPTransport {}

/// Talks to the NurseMate API, whose contract is `backend/openapi.json`.
struct APIClient: Sendable {
    private let baseURL: URL
    private let transport: any HTTPTransport

    init(baseURL: URL, transport: any HTTPTransport = URLSession.uncached) {
        self.baseURL = baseURL
        self.transport = transport
    }

    func signIn(email: String, password: String) async throws -> NewSession {
        try decode(await send("POST", "v1/session", body: encode(Credentials(email: email, password: password))))
    }

    func signOut(token: String) async throws {
        _ = try await send("DELETE", "v1/session", token: token)
    }

    /// Deletes the signed-in nurse's account, which also ends every session.
    func deleteAccount(token: String) async throws {
        _ = try await send("DELETE", "v1/me", token: token)
    }

    func me(token: String) async throws -> Nurse {
        try decode(await send("GET", "v1/me", token: token))
    }

    func updateProfile(_ draft: ProfileDraft, token: String) async throws -> Nurse {
        try decode(await send("PATCH", "v1/me", token: token, body: encode(draft)))
    }

    func nurses(token: String) async throws -> [Nurse] {
        try decode(await send("GET", "v1/nurses", token: token))
    }

    func send(
        _ method: String,
        _ path: String,
        query: [URLQueryItem] = [],
        token: String? = nil,
        body: Data? = nil
    ) async throws -> Data {
        var request = URLRequest(url: baseURL.appending(path: path).appending(queryItems: query))
        request.httpMethod = method
        request.httpBody = body
        if body != nil {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        if let token {
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await transport.data(for: request)
        } catch let error as URLError where error.code != .cancelled {
            throw APIError.unreachable
        }
        guard let status = (response as? HTTPURLResponse)?.statusCode else {
            throw APIError.unexpected
        }
        guard (200..<300).contains(status) else {
            let code = try? JSONDecoder().decode(ErrorBody.self, from: data).code
            throw APIError(code: code)
        }
        return data
    }

    /// Sends a request to a pre-signed storage link, which carries its own
    /// authorization, so no token goes with it.
    @discardableResult
    func sendToStorage(_ request: URLRequest) async throws -> Data {
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await transport.data(for: request)
        } catch let error as URLError where error.code != .cancelled {
            throw APIError.unreachable
        }
        guard let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status) else {
            throw APIError.unexpected
        }
        return data
    }

    func encode(_ value: some Encodable) throws -> Data {
        let encoder = JSONEncoder()
        encoder.keyEncodingStrategy = .convertToSnakeCase
        encoder.dateEncodingStrategy = .iso8601
        return try encoder.encode(value)
    }

    func decode<Value: Decodable>(_ data: Data) throws -> Value {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        decoder.dateDecodingStrategy = .custom { decoder in
            let container = try decoder.singleValueContainer()
            let text = try container.decode(String.self)
            // The API leaves out fractions of a second when there are none.
            guard let date = (try? Date(text, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true)))
                ?? (try? Date(text, strategy: .iso8601))
            else {
                throw DecodingError.dataCorruptedError(in: container, debugDescription: "Not a date")
            }
            return date
        }
        do {
            return try decoder.decode(Value.self, from: data)
        } catch {
            throw APIError.unexpected
        }
    }
}

private struct Credentials: Encodable {
    let email: String
    let password: String
}

private struct ErrorBody: Decodable {
    let code: String
}

extension URLSession {
    /// Keeps no response, cookie or credential on the device.
    static let uncached: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        configuration.timeoutIntervalForRequest = 20
        configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
        return URLSession(configuration: configuration)
    }()
}

extension URL {
    /// Set per build configuration in `project.yml`.
    static let apiBase: URL = {
        guard let value = Bundle.main.object(forInfoDictionaryKey: "APIBaseURL") as? String,
              let url = URL(string: value)
        else { fatalError("APIBaseURL is missing from Info.plist") }
        return url
    }()
}
