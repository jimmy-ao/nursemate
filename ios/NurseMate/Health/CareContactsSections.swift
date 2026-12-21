import SwiftUI

/// The patient's doctor, emergency contact and notes.
struct CareContactsSections: View {
    let contacts: CareContacts

    var body: some View {
        if let contact = contacts.emergencyContact {
            Section("Emergency contact") {
                Text([contact.name, contact.relationship].compactMap(\.self).joined(separator: ", "))
                phone(contact.phone)
            }
        }
        if let doctor = contacts.generalPractitioner {
            Section("General practitioner") {
                Text(doctor.name)
                if let number = doctor.phone { phone(number) }
                if let email = doctor.email { Text(email) }
                if let address = doctor.address { Text(address) }
                if let number = doctor.professionalId { LabeledContent("RPPS number", value: number) }
            }
        }
        if let notes = contacts.notes {
            Section("Notes") { Text(notes) }
        }
    }

    @ViewBuilder
    private func phone(_ number: String) -> some View {
        if let url = URL(string: "tel:\(number)") {
            Link(destination: url) { Label(number, systemImage: "phone") }
        }
    }
}
