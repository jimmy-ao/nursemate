import SwiftUI

/// Today's visits in order, each with directions in Maps. Addresses go to
/// Maps only when the nurse taps "Directions".
struct RoundView: View {
    let round: Round

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Group {
                if round.stops.isEmpty {
                    ContentUnavailableView(
                        "No visits today",
                        systemImage: "car",
                        description: Text("Your cares that start today show here, in order.")
                    )
                } else {
                    let next = round.next()
                    List {
                        ForEach(Array(round.stops.enumerated()), id: \.element.id) { index, stop in
                            StopRow(number: index + 1, stop: stop, isNext: stop.id == next?.id)
                        }
                    }
                }
            }
            .navigationTitle("Today’s round")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Close") { dismiss() }
                }
            }
        }
    }
}

private struct StopRow: View {
    let number: Int
    let stop: Round.Stop
    let isNext: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Text(verbatim: "\(number)")
                .font(.headline.monospacedDigit())
                .frame(minWidth: 28, minHeight: 28)
                .background(isNext ? Color.accentColor : Color.secondary.opacity(0.2), in: .circle)
                .foregroundStyle(isNext ? Color.white : Color.primary)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text(stop.startsAt.formatted(date: .omitted, time: .shortened))
                        .font(.subheadline.monospacedDigit().weight(.semibold))
                    if isNext {
                        Text("Next").font(.caption.weight(.semibold)).foregroundStyle(.tint)
                    } else if stop.isDone {
                        Text("Done").font(.caption).foregroundStyle(.secondary)
                    }
                }
                Text(stop.patient.fullName).font(.headline)
                ForEach(stop.cares) { care in
                    Label(care.action, systemImage: care.treatmentType.symbol)
                        .font(.subheadline)
                        .lineLimit(2)
                }
                Text(stop.patient.location.lines.joined(separator: ", "))
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if let url = stop.directionsURL, !stop.isDone {
                    Link(destination: url) {
                        Label("Directions", systemImage: "arrow.triangle.turn.up.right.diamond")
                    }
                    .font(.subheadline.weight(.semibold))
                    .padding(.top, 2)
                }
            }
        }
        .opacity(stop.isDone ? 0.6 : 1)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Stop \(number)"))
    }
}
