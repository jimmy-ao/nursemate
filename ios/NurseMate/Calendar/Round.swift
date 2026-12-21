import Foundation

/// A nurse's visits of one day, in the order of their start times. Cares
/// at the same home within 15 minutes of each other make one stop.
struct Round: Sendable {
    struct Stop: Identifiable, Sendable {
        let cares: [Care]

        var id: UUID { cares[0].id }
        var patient: Care.Patient { cares[0].patient }
        var startsAt: Date { cares[0].startsAt }
        var endsAt: Date { cares.map(\.endsAt).max() ?? startsAt }
        var isDone: Bool { cares.allSatisfy { $0.status != .planned } }

        /// Turn-by-turn directions from where the nurse is, in Apple Maps.
        var directionsURL: URL? {
            var components = URLComponents()
            components.scheme = "maps"
            components.host = ""
            components.queryItems = [
                URLQueryItem(name: "daddr", value: patient.location.lines.joined(separator: ", ")),
                URLQueryItem(name: "dirflg", value: "d")
            ]
            return components.url
        }
    }

    let stops: [Stop]

    /// Longest wait between two cares at one home that still counts as one visit.
    static let sameVisitGap: TimeInterval = 15 * 60

    /// The visits that start on `day`, leaving out cancelled cares.
    init(cares: [Care], on day: Date, calendar: Calendar = .current) {
        let visits = cares
            .filter { $0.status != .cancelled && calendar.isDate($0.startsAt, inSameDayAs: day) }
            .sorted { ($0.startsAt, $0.id.uuidString) < ($1.startsAt, $1.id.uuidString) }
        var stops: [[Care]] = []
        for care in visits {
            if let last = stops.last?.last, last.patient.id == care.patient.id,
               care.startsAt.timeIntervalSince(last.endsAt) <= Self.sameVisitGap {
                stops[stops.count - 1].append(care)
            } else {
                stops.append([care])
            }
        }
        self.stops = stops.map(Stop.init)
    }

    /// The first stop with care still to give that hasn't ended by `now`.
    func next(at now: Date = .now) -> Stop? {
        stops.first { !$0.isDone && $0.endsAt > now }
    }
}
