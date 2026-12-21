import SwiftUI

/// One care on one day. A care over several days is marked on its first and
/// last day, and shown as continuing on the days between.
struct CareRow: View {
    let care: Care
    let day: Date
    /// Shown in the group calendar.
    var nurse: Nurse?
    /// The nurse's colour in the group calendar; the app's accent otherwise.
    var tint: Color = .accentColor
    /// Shown where cares of different days are listed together.
    var showsDate = false

    private var role: Care.DayRole { care.role(on: day) ?? .single }

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            DayMarker(role: role, tint: tint)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline) {
                    let date = care.startsAt.formatted(.dateTime.weekday().day().month())
                    Text(showsDate ? "\(date), \(timing)" : timing)
                        .font(.subheadline.monospacedDigit().weight(.semibold))
                    if let badge {
                        Text(badge)
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Color.accentColor.opacity(0.15), in: .capsule)
                            .foregroundStyle(Color.accentColor)
                    }
                }
                Text(care.patient.fullName).font(.headline)
                Label(care.action, systemImage: care.treatmentType.symbol)
                    .font(.subheadline)
                    .lineLimit(2)
                if let nurse {
                    Label {
                        Text(nurse.fullName).foregroundStyle(.secondary)
                    } icon: {
                        Image(systemName: "person.fill").foregroundStyle(tint)
                    }
                    .font(.footnote)
                }
            }
            .strikethrough(care.status == .cancelled)
            Spacer(minLength: 0)
            Image(systemName: care.status.symbol)
                .foregroundStyle(care.status == .done ? AnyShapeStyle(Color.accentColor) : AnyShapeStyle(.secondary))
                .accessibilityLabel(care.status.name)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }

    private var timing: String {
        let start = care.startsAt.formatted(date: .omitted, time: .shortened)
        let end = care.endsAt.formatted(date: .omitted, time: .shortened)
        return switch role {
        case .single: "\(start) – \(end)"
        case .first: String(localized: "From \(start)")
        case .middle: String(localized: "All day")
        case .last: String(localized: "Until \(end)")
        }
    }

    private var badge: String? {
        switch role {
        case .single: nil
        case .first: String(localized: "First day")
        case .middle: String(localized: "Continues")
        case .last: String(localized: "Last day")
        }
    }
}

/// A bar on the side of the row: it opens on the first day, runs through
/// the days between and closes on the last day.
private struct DayMarker: View {
    let role: Care.DayRole
    let tint: Color

    var body: some View {
        VStack(spacing: 0) {
            Circle()
                .fill(tint)
                .frame(width: 10, height: 10)
                .opacity(role == .first || role == .single ? 1 : 0)
            Rectangle()
                .fill(tint.opacity(role == .single ? 0 : 0.5))
                .frame(width: 4)
                .overlay {
                    if role == .middle {
                        Rectangle().stroke(tint, style: StrokeStyle(lineWidth: 2, dash: [3, 3]))
                    }
                }
            Circle()
                .fill(tint)
                .frame(width: 10, height: 10)
                .opacity(role == .last ? 1 : 0)
        }
        .frame(width: 10)
        .padding(.vertical, role == .middle ? -6 : 0)
        .accessibilityHidden(true)
    }
}
