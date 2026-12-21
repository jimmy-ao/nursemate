import XCTest
@testable import NurseMate

@MainActor
final class SessionStoreTests: XCTestCase {
    private final class MemoryTokenStore: TokenStore {
        var token: String?
        init(_ token: String? = nil) { self.token = token }
        func load() -> String? { token }
        func save(_ token: String) { self.token = token }
        func clear() { token = nil }
    }

    private let nurses = """
    [{"id":"00000000-0000-0000-0000-000000000001","first_name":"Camille","last_name":"Démo",
      "phone_number":null,"email":"camille.demo@example.com",
      "location":{"street":null,"postal_code":"00000","city":"Ville-Démo","country":"France"}}]
    """

    private func makeStore(_ transport: StubTransport, _ tokens: MemoryTokenStore) throws -> SessionStore {
        let url = try XCTUnwrap(URL(string: "https://api.example.com"))
        return SessionStore(api: APIClient(baseURL: url, transport: transport), tokens: tokens)
    }

    func testSigningInKeepsTheTokenAndSendsIt() async throws {
        let transport = StubTransport(201, #"{"token":"abc","expires_at":"2030-01-01T00:00:00Z"}"#)
        let tokens = MemoryTokenStore()
        let store = try makeStore(transport, tokens)
        XCTAssertFalse(store.isSignedIn)

        try await store.signIn(email: "camille.demo@example.com", password: "demo")
        XCTAssertTrue(store.isSignedIn)
        XCTAssertEqual(tokens.token, "abc")

        await transport.respond(200, nurses)
        let team = try await store.call { try await $0.nurses(token: $1) }
        XCTAssertEqual(team.first?.firstName, "Camille")
        XCTAssertEqual(team.first?.location.lines, ["00000 Ville-Démo", "France"])
        let request = await transport.requests.last
        XCTAssertEqual(request?.url?.path(), "/v1/nurses")
        XCTAssertEqual(request?.value(forHTTPHeaderField: "Authorization"), "Bearer abc")
    }

    func testWrongPasswordStaysSignedOut() async throws {
        let transport = StubTransport(401, #"{"code":"invalid_credentials","message":""}"#)
        let store = try makeStore(transport, MemoryTokenStore())
        await assertThrows(.invalidCredentials) {
            try await store.signIn(email: "camille.demo@example.com", password: "wrong")
        }
        XCTAssertFalse(store.isSignedIn)
    }

    func testDeletingTheAccountSignsOut() async throws {
        let tokens = MemoryTokenStore("abc")
        let transport = StubTransport(204)
        let store = try makeStore(transport, tokens)
        try await store.deleteAccount()
        let request = await transport.requests.last
        XCTAssertEqual(request?.httpMethod, "DELETE")
        XCTAssertEqual(request?.url?.path(), "/v1/me")
        XCTAssertFalse(store.isSignedIn)
        XCTAssertNil(tokens.token)
    }

    func testARefusedDeletionKeepsTheSessionAndSaysWhy() async throws {
        let tokens = MemoryTokenStore("abc")
        let body = #"{"code":"planned_cares_remain","message":""}"#
        let store = try makeStore(StubTransport(409, body), tokens)
        await assertThrows(.plannedCaresRemain) { try await store.deleteAccount() }
        XCTAssertTrue(store.isSignedIn)
        XCTAssertEqual(tokens.token, "abc")
    }

    func testTheUnreadBadgeKeepsItsCountWhenOffline() async throws {
        let store = try makeStore(StubTransport(200, #"{"count":3}"#), MemoryTokenStore("abc"))
        await store.refreshUnreadHandovers()
        XCTAssertEqual(store.unreadHandovers, 3)

        let offline = try makeStore(StubTransport(failure: .notConnectedToInternet), MemoryTokenStore("abc"))
        await offline.refreshUnreadHandovers()
        XCTAssertEqual(offline.unreadHandovers, 0)
        XCTAssertTrue(offline.isSignedIn)
    }

    func testSigningOutClearsTheUnreadBadge() async throws {
        let store = try makeStore(StubTransport(200, #"{"count":2}"#), MemoryTokenStore("abc"))
        await store.refreshUnreadHandovers()
        await store.signOut()
        XCTAssertEqual(store.unreadHandovers, 0)
    }

    func testAnEndedSessionSignsOut() async throws {
        let tokens = MemoryTokenStore("old")
        let store = try makeStore(StubTransport(401, #"{"code":"unauthorized","message":""}"#), tokens)
        XCTAssertTrue(store.isSignedIn)
        await assertThrows(.unauthorized) { _ = try await store.call { try await $0.me(token: $1) } }
        XCTAssertFalse(store.isSignedIn)
        XCTAssertNil(tokens.token)
    }

    func testBeingOfflineKeepsTheSession() async throws {
        let store = try makeStore(StubTransport(failure: .notConnectedToInternet), MemoryTokenStore("abc"))
        await assertThrows(.unreachable) { _ = try await store.call { try await $0.me(token: $1) } }
        XCTAssertTrue(store.isSignedIn)
    }

    func testSigningOutOfflineStillClearsTheDevice() async throws {
        let tokens = MemoryTokenStore("abc")
        let store = try makeStore(StubTransport(failure: .notConnectedToInternet), tokens)
        await store.signOut()
        XCTAssertFalse(store.isSignedIn)
        XCTAssertNil(tokens.token)
    }

    func testKeychainRoundTrip() throws {
        let keychain = KeychainTokenStore()
        let existing = keychain.load()
        defer {
            keychain.clear()
            if let existing { try? keychain.save(existing) }
        }
        try keychain.save("first")
        try keychain.save("second")
        XCTAssertEqual(keychain.load(), "second")
        keychain.clear()
        XCTAssertNil(keychain.load())
    }

    private func assertThrows(
        _ expected: APIError,
        line: UInt = #line,
        _ body: () async throws -> Void
    ) async {
        do {
            try await body()
            XCTFail("Expected \(expected)", line: line)
        } catch {
            XCTAssertEqual(error as? APIError, expected, line: line)
        }
    }
}
