import Foundation

/// A day without a time or time zone, such as a birth date. Sent as "2026-01-31".
struct CalendarDate: Codable, Hashable, Sendable {
    private let year: Int
    private let month: Int
    private let day: Int

    private static let calendar = Calendar(identifier: .gregorian)

    init(_ date: Date) {
        let parts = Self.calendar.dateComponents([.year, .month, .day], from: date)
        year = parts.year ?? 0
        month = parts.month ?? 0
        day = parts.day ?? 0
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let parts = try container.decode(String.self).split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Not a date")
        }
        (year, month, day) = (parts[0], parts[1], parts[2])
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(String(format: "%04d-%02d-%02d", year, month, day))
    }

    /// Noon on that day, so that a clock change never moves it to another day.
    var date: Date {
        Self.calendar.date(from: DateComponents(year: year, month: month, day: day, hour: 12)) ?? .distantPast
    }

    var formatted: String {
        date.formatted(date: .long, time: .omitted)
    }

    func age(on today: Date = .now) -> Int {
        Self.calendar.dateComponents([.year], from: Self.calendar.startOfDay(for: date), to: today).year ?? 0
    }
}
