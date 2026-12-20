import Foundation

enum APIError: Error, Equatable {
    case invalidCredentials
    case tooManyAttempts
    case unauthorized
    case unreachable
    case notFound
    case conflict
    case invalid
    case unexpected

    init(code: String?) {
        self = switch code {
        case "invalid_credentials": .invalidCredentials
        case "too_many_attempts": .tooManyAttempts
        case "unauthorized": .unauthorized
        case "not_found": .notFound
        case "conflict": .conflict
        case "validation_failed": .invalid
        default: .unexpected
        }
    }
}

extension APIError: LocalizedError {
    var errorDescription: String? {
        switch self {
        case .invalidCredentials:
            String(localized: "The email or password is incorrect.")
        case .tooManyAttempts:
            String(localized: "Too many attempts. Try again in a few minutes.")
        case .unauthorized:
            String(localized: "Your session has ended. Sign in again.")
        case .unreachable:
            String(localized: "Can’t reach NurseMate. Check your connection and try again.")
        case .notFound:
            String(localized: "This is no longer available.")
        case .conflict:
            String(localized: "Someone else changed this since you opened it. Cancel, then open it again.")
        case .invalid:
            String(localized: "Some of the information isn’t valid. Check it and try again.")
        case .unexpected:
            String(localized: "Something went wrong. Try again.")
        }
    }
}
