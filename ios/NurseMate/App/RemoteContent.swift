import SwiftUI

/// Loads a value, then shows it, or an error with a way to try again.
struct RemoteContent<Value: Sendable, Content: View>: View {
    let load: () async throws -> Value
    @ViewBuilder let content: (Value) -> Content

    @State private var value: Value?
    @State private var errorMessage: String?

    var body: some View {
        Group {
            if let value {
                content(value)
            } else if let errorMessage {
                ContentUnavailableView {
                    Label("Couldn’t load", systemImage: "wifi.exclamationmark")
                } description: {
                    Text(errorMessage)
                } actions: {
                    Button("Try again") {
                        Task { await reload() }
                    }
                }
            } else {
                ProgressView()
            }
        }
        .task { await reload() }
        .refreshable { await reload() }
    }

    private func reload() async {
        do {
            value = try await load()
            errorMessage = nil
        } catch is CancellationError {
        } catch let error as URLError where error.code == .cancelled {
        } catch {
            errorMessage = (error as? APIError ?? .unexpected).localizedDescription
        }
    }
}
