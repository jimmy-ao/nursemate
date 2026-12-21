import SwiftUI

/// A colour for each nurse of the group calendar. Colours follow the order
/// of the team list, so two nurses share a colour only past the palette's
/// size. The nurse's name is always shown too, so colour is never the only cue.
enum NursePalette {
    /// System colours, which adapt to dark mode and Increase Contrast.
    static let colors: [Color] = [.blue, .orange, .purple, .pink, .teal, .indigo, .brown, .cyan]

    static func index(of nurseID: UUID, in nurses: [Nurse]) -> Int? {
        nurses.firstIndex { $0.id == nurseID }.map { $0 % colors.count }
    }

    static func color(for nurseID: UUID, in nurses: [Nurse]) -> Color {
        index(of: nurseID, in: nurses).map { colors[$0] } ?? .gray
    }
}
