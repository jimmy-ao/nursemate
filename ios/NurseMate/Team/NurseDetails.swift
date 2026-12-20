import SwiftUI

/// List sections with a nurse's contact details.
struct NurseDetails: View {
    let nurse: Nurse

    var body: some View {
        Section("Contact") {
            if let phone = nurse.phoneNumber, let url = URL(string: "tel:\(phone)") {
                LabeledContent("Phone") { Link(phone, destination: url) }
            }
            if let url = URL(string: "mailto:\(nurse.email)") {
                LabeledContent("Email") { Link(nurse.email, destination: url) }
            }
        }
        if !nurse.location.lines.isEmpty {
            Section("Practice address") {
                Text(nurse.location.lines.joined(separator: "\n"))
                    .textSelection(.enabled)
            }
        }
    }
}
