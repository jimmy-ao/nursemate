import Observation

/// Holds the signed-in session and makes every call that needs one.
@MainActor
@Observable
final class SessionStore {
    private(set) var isSignedIn: Bool
    /// For the Handover tab's badge.
    private(set) var unreadHandovers = 0

    private let api: APIClient
    private let tokens: any TokenStore
    private var token: String?

    init(api: APIClient, tokens: any TokenStore) {
        self.api = api
        self.tokens = tokens
        let saved = tokens.load()
        token = saved
        isSignedIn = saved != nil
    }

    func signIn(email: String, password: String) async throws {
        let session = try await api.signIn(email: email, password: password)
        try tokens.save(session.token)
        token = session.token
        isSignedIn = true
    }

    /// Always signs out on this device, even when the API can't be reached.
    /// The session then expires on the server by itself.
    func signOut() async {
        guard let token else { return }
        clear()
        try? await api.signOut(token: token)
    }

    /// Deletes the account on the server, then forgets the session here.
    func deleteAccount() async throws {
        try await call { try await $0.deleteAccount(token: $1) }
        clear()
    }

    /// Makes a call with the session's token, and signs out if it has ended.
    func call<Value: Sendable>(
        _ request: (APIClient, String) async throws -> Value
    ) async throws -> Value {
        guard let token else { throw APIError.unauthorized }
        do {
            return try await request(api, token)
        } catch APIError.unauthorized {
            // A late reply to an old session must not end a newer one.
            if token == self.token { clear() }
            throw APIError.unauthorized
        }
    }

    /// Keeps the last count if the API can't be reached.
    func refreshUnreadHandovers() async {
        if let count = try? await call({ try await $0.unreadHandoverCount(token: $1) }) {
            unreadHandovers = count
        }
    }

    private func clear() {
        unreadHandovers = 0
        token = nil
        tokens.clear()
        isSignedIn = false
    }
}
