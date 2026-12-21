import Foundation

enum APIError: Error, Equatable {
    case invalidCredentials
    case tooManyAttempts
    case unauthorized
    case unreachable
    case notFound
    case conflict
    case invalid
    /// The account can't be deleted while it has planned cares.
    case plannedCaresRemain
    /// The account can't be deleted: it is the only nurse of a practice with patients.
    case onlyNurseOfPractice
    /// Joining with a code for a practice the nurse is already in.
    case alreadyMember
    case tooManyInvites
    /// Removing a nurse who still has planned cares in the practice.
    case nurseHasPlannedCares
    case unexpected

    /// The API's error codes, from `ErrorBody.code`.
    private static let codes: [String: APIError] = [
        "invalid_credentials": .invalidCredentials,
        "too_many_attempts": .tooManyAttempts,
        "unauthorized": .unauthorized,
        "not_found": .notFound,
        "conflict": .conflict,
        "validation_failed": .invalid,
        "planned_cares_remain": .plannedCaresRemain,
        "only_nurse_of_practice": .onlyNurseOfPractice,
        "already_member": .alreadyMember,
        "too_many_invites": .tooManyInvites,
        "nurse_has_planned_cares": .nurseHasPlannedCares
    ]

    init(code: String?) {
        self = code.flatMap { Self.codes[$0] } ?? .unexpected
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
        case .plannedCaresRemain:
            String(localized: """
                You still have planned cares. Give them to another nurse, or cancel \
                them, first.
                """)
        case .onlyNurseOfPractice:
            String(localized: """
                You are the only nurse of a practice that has patients. Add a nurse or \
                archive its patients first.
                """)
        case .alreadyMember:
            String(localized: "You are already a member of this practice.")
        case .tooManyInvites:
            String(localized: "This practice has too many unused codes. Wait for some to expire.")
        case .nurseHasPlannedCares:
            String(localized: """
            This nurse still has planned cares here. Give them to another nurse, \
            or cancel them, first.
            """)
        case .unexpected:
            String(localized: "Something went wrong. Try again.")
        }
    }
}
