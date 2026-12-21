import SwiftUI

/// What the nurse can change in their own profile. The email is their
/// sign-in, so it is not changed here.
struct ProfileDraft: Encodable, Equatable, Sendable {
    var firstName: String
    var lastName: String
    var phoneNumber: String?
    var location: Location

    struct Location: Encodable, Equatable, Sendable {
        var street: String?
        var postalCode: String?
        var city: String?
        var country: String?
    }

    init(_ nurse: Nurse) {
        firstName = nurse.firstName
        lastName = nurse.lastName
        phoneNumber = nurse.phoneNumber
        location = Location(
            street: nurse.location.street,
            postalCode: nurse.location.postalCode,
            city: nurse.location.city,
            country: nurse.location.country
        )
    }

    private enum CodingKeys: String, CodingKey {
        case firstName, lastName, phoneNumber, location
    }

    /// Sends a removed phone number as `null`; a left-out one would be kept.
    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(firstName, forKey: .firstName)
        try container.encode(lastName, forKey: .lastName)
        try container.encode(phoneNumber, forKey: .phoneNumber)
        try container.encode(location, forKey: .location)
    }

    /// Trimmed, with blank lines left out.
    var cleaned: ProfileDraft {
        var draft = self
        draft.firstName = firstName.trimmed
        draft.lastName = lastName.trimmed
        draft.phoneNumber = phoneNumber?.filter { !$0.isWhitespace }.nilIfBlank
        draft.location.street = location.street?.nilIfBlank
        draft.location.postalCode = location.postalCode?.nilIfBlank
        draft.location.city = location.city?.nilIfBlank
        draft.location.country = location.country?.nilIfBlank
        return draft
    }

    /// The API takes international (E.164) numbers, such as +33199000001.
    var hasValidPhone: Bool {
        guard let phone = cleaned.phoneNumber else { return true }
        return phone.wholeMatch(of: /\+[1-9][0-9]{6,14}/) != nil
    }

    var canSave: Bool {
        let draft = cleaned
        return !draft.firstName.isEmpty && !draft.lastName.isEmpty && hasValidPhone
            && draft.firstName.count <= 100 && draft.lastName.count <= 100
    }
}

struct ProfileForm: View {
    let saved: () -> Void

    @Environment(SessionStore.self) private var session
    @State private var draft: ProfileDraft
    private let original: ProfileDraft

    init(nurse: Nurse, saved: @escaping () -> Void) {
        original = ProfileDraft(nurse)
        _draft = State(initialValue: original)
        self.saved = saved
    }

    var body: some View {
        EditSheet(title: "Edit profile", canSave: draft.canSave && draft.cleaned != original.cleaned) {
            let draft = draft.cleaned
            _ = try await session.call { try await $0.updateProfile(draft, token: $1) }
            saved()
        } content: {
            Section {
                LabeledField("First name", text: $draft.firstName)
                LabeledField("Last name", text: $draft.lastName)
            }
            Section {
                LabeledField("Phone number", text: text($draft.phoneNumber))
                    .keyboardType(.phonePad)
                    .textContentType(.telephoneNumber)
            } footer: {
                if draft.hasValidPhone {
                    Text("In international format, such as +33 6 12 34 56 78.")
                } else {
                    Text("Start with + and the country code, such as +33 6 12 34 56 78.")
                        .foregroundStyle(.red)
                }
            }
            Section {
                LabeledField("Street", text: text($draft.location.street))
                LabeledField("Postal code", text: text($draft.location.postalCode))
                LabeledField("City", text: text($draft.location.city))
                LabeledField("Country", text: text($draft.location.country))
            } header: {
                Text("Practice address")
            } footer: {
                Text("Your base for rounds. Other nurses of your practices can see it.")
            }
        }
    }

    private func text(_ value: Binding<String?>) -> Binding<String> {
        Binding(get: { value.wrappedValue ?? "" }, set: { value.wrappedValue = $0 })
    }
}
