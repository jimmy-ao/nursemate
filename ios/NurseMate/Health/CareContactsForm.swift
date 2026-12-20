import SwiftUI

struct CareContactsForm: View {
    let patientID: UUID
    private let version: Int

    @Environment(SessionStore.self) private var session
    @State private var doctor: GeneralPractitioner
    @State private var contact: EmergencyContact
    @State private var notes: String

    init(patientID: UUID, record: HealthRecord) {
        self.patientID = patientID
        version = record.version
        let contacts = record.careContacts
        _doctor = State(initialValue: contacts.generalPractitioner ?? GeneralPractitioner(name: ""))
        _contact = State(initialValue: contacts.emergencyContact ?? EmergencyContact(name: "", phone: ""))
        _notes = State(initialValue: contacts.notes ?? "")
    }

    var body: some View {
        EditSheet(title: "Contacts and notes", canSave: problem == nil, save: save) {
            if let problem {
                Text(problem).foregroundStyle(.secondary)
            }
            Section("Emergency contact") {
                LabeledField("Name", text: $contact.name)
                LabeledField("Relationship", text: $contact.relationship.orEmpty)
                LabeledField("Phone", text: $contact.phone).keyboardType(.phonePad)
            }
            Section("General practitioner") {
                LabeledField("Name", text: $doctor.name)
                LabeledField("Phone", text: $doctor.phone.orEmpty).keyboardType(.phonePad)
                LabeledField("Email", text: $doctor.email.orEmpty)
                    .keyboardType(.emailAddress)
                    .textInputAutocapitalization(.never)
                LabeledField("Address", text: $doctor.address.orEmpty, axis: .vertical)
                LabeledField("RPPS number", text: $doctor.professionalId.orEmpty)
            }
            Section("Notes") {
                LabeledField("Notes", text: $notes, axis: .vertical)
            }
        }
    }

    private var hasContact: Bool {
        ![contact.name, contact.phone, contact.relationship ?? ""].allSatisfy(\.trimmed.isEmpty)
    }

    private var hasDoctor: Bool {
        ![doctor.name, doctor.phone ?? "", doctor.email ?? "", doctor.address ?? "", doctor.professionalId ?? ""]
            .allSatisfy(\.trimmed.isEmpty)
    }

    /// Why this can't be saved yet. A contact left entirely empty is fine.
    private var problem: LocalizedStringKey? {
        if hasContact, contact.name.trimmed.isEmpty || PhoneNumber.international(contact.phone) == nil {
            return "The emergency contact needs a name and a valid phone number."
        }
        if hasDoctor, doctor.name.trimmed.isEmpty {
            return "The general practitioner needs a name."
        }
        if let phone = doctor.phone?.nilIfBlank, PhoneNumber.international(phone) == nil {
            return "The general practitioner’s phone number is not valid."
        }
        return nil
    }

    private func save() async throws {
        var doctor = doctor
        var contact = contact
        doctor.phone = doctor.phone.flatMap(PhoneNumber.international)
        contact.phone = PhoneNumber.international(contact.phone) ?? contact.phone
        let update = CareContactsUpdate(version: version, contacts: CareContacts(
            generalPractitioner: hasDoctor ? doctor : nil,
            emergencyContact: hasContact ? contact : nil,
            notes: notes.nilIfBlank
        ))
        try await session.call { [patientID] in
            try await $0.updateCareContacts(of: patientID, update, token: $1)
        }
    }
}
