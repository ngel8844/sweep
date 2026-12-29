import AppKit
import SweepCore

/// The background app behind Finder's "Move Contents to Trash" service.
///
/// macOS launches it when the service is chosen and it quits as soon as the
/// sweep is done. Opened by hand, it only explains where to find the service.
final class App: NSObject, NSApplicationDelegate {
    static let shared = App()

    private static let idleLimit: TimeInterval = 30
    private var requested = false

    func run() {
        let app = NSApplication.shared
        app.delegate = self
        app.servicesProvider = self
        app.setActivationPolicy(.accessory)
        app.run()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSUpdateDynamicServices()

        let openedByHand = notification.userInfo?[NSApplication.launchIsDefaultUserInfoKey] as? Bool ?? false
        if openedByHand {
            tell("Sweep is ready", """
                Right-click a folder in Finder and choose Move Contents to Trash. On a long menu it sits under Services.

                Press ⌘Z in Finder to put everything back.
                """)
            NSApp.terminate(nil)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.idleLimit) {
            if !self.requested { NSApp.terminate(nil) }
        }
    }

    /// Named by `NSMessage` in Info.plist.
    @objc func sweep(_ pasteboard: NSPasteboard, userData: String, error: AutoreleasingUnsafeMutablePointer<NSString>) {
        let folders = pasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true])
        requested = true

        // Finder is waiting on this call, and the sweep needs Finder, so the
        // work has to start after returning.
        DispatchQueue.main.async {
            self.sweep(folders as? [URL] ?? [])
            NSApp.terminate(nil)
        }
    }

    private func sweep(_ folders: [URL]) {
        do {
            let outcome = try Sweeper().sweep(folders)
            if !outcome.left.isEmpty {
                tell(outcome.summary, "They may be locked or in use.")
            }
        } catch {
            tell("Nothing was moved", error.localizedDescription)
        }
    }

    private func tell(_ message: String, _ detail: String) {
        NSApp.activate(ignoringOtherApps: true)
        let alert = NSAlert()
        alert.messageText = message
        alert.informativeText = detail
        alert.runModal()
    }
}
