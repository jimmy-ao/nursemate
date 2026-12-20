import UIKit

/// Hides the app while it is in the background, so patient data never shows in
/// the app switcher. Added to the window itself to also cover open sheets.
@MainActor
final class PrivacyCover {
    private var covers: [ObjectIdentifier: UIView] = [:]

    init() {
        observe(UIScene.willDeactivateNotification) { $0.cover($1) }
        observe(UIScene.didActivateNotification) { $0.uncover($1) }
        observe(UIScene.didDisconnectNotification) { $0.uncover($1) }
    }

    private func observe(
        _ name: Notification.Name,
        _ action: @escaping @MainActor (PrivacyCover, UIWindowScene) -> Void
    ) {
        NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] note in
            let scene = note.object as? UIWindowScene
            MainActor.assumeIsolated {
                guard let self, let scene else { return }
                action(self, scene)
            }
        }
    }

    private func cover(_ scene: UIWindowScene) {
        guard covers[ObjectIdentifier(scene)] == nil, let window = scene.keyWindow else { return }
        let cover = UIVisualEffectView(effect: UIBlurEffect(style: .systemThickMaterial))
        cover.frame = window.bounds
        cover.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        cover.isUserInteractionEnabled = false
        window.addSubview(cover)
        covers[ObjectIdentifier(scene)] = cover
    }

    private func uncover(_ scene: UIWindowScene) {
        covers.removeValue(forKey: ObjectIdentifier(scene))?.removeFromSuperview()
    }
}
