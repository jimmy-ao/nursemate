import SwiftUI

struct HealthItemRow: View {
    let details: HealthDetails

    var body: some View {
        VStack(alignment: .leading) {
            switch details {
            case .allergy(let allergy):
                Text(allergy.substance)
                secondary([allergy.severity.name, allergy.reaction])
            case .condition(let condition):
                Text(condition.name)
                secondary([condition.since?.formatted, condition.notes])
            case .medication(let medication):
                Text(medication.name)
                secondary([medication.dosage, medication.frequency, period(medication)])
            }
        }
    }

    private func period(_ medication: HealthDetails.Medication) -> String? {
        switch (medication.startDate?.formatted, medication.endDate?.formatted) {
        case (let start?, let end?): String(localized: "From \(start) to \(end)")
        case (let start?, nil): String(localized: "Since \(start)")
        case (nil, let end?): String(localized: "Until \(end)")
        case (nil, nil): nil
        }
    }

    @ViewBuilder
    private func secondary(_ parts: [String?]) -> some View {
        let text = parts.compactMap(\.self).joined(separator: ", ")
        if !text.isEmpty {
            Text(text).font(.subheadline).foregroundStyle(.secondary)
        }
    }
}

extension HealthDetails.Severity {
    var name: String {
        switch self {
        case .mild: String(localized: "Mild")
        case .moderate: String(localized: "Moderate")
        case .severe: String(localized: "Severe")
        }
    }
}
