import Foundation

struct Nurse: Decodable, Identifiable, Hashable, Sendable {
    let id: UUID
    let firstName: String
    let lastName: String
    let phoneNumber: String?
    let email: String
    let location: Location

    struct Location: Decodable, Hashable, Sendable {
        let street: String?
        let postalCode: String?
        let city: String?
        let country: String?

        /// The address on separate lines, without the empty parts.
        var lines: [String] {
            let town = [postalCode, city].compactMap(\.self).joined(separator: " ")
            return [street, town, country].compactMap(\.self).filter { !$0.isEmpty }
        }
    }

    var fullName: String {
        var name = PersonNameComponents()
        name.givenName = firstName
        name.familyName = lastName
        return name.formatted()
    }
}
