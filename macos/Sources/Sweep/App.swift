import AppKit
import SweepCore

/// The background app behind Sweep's two services in Finder.
///
/// macOS launches it when a service is chosen and it quits as soon as the
/// work is done. Opened by hand, it only explains where to find the services.
final class App: NSObject, NSApplicationDelegate {
    static let shared = App()

    private static let idleLimit: TimeInterval = 30

    /// How long a search for duplicates may run before it shows that it is
    /// still going.
    private static let patience: TimeInterval = 0.5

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

        // macOS 26 calls a launch for a service an ordinary one, but by then
        // the request is already here.
        let ordinary = notification.userInfo?[NSApplication.launchIsDefaultUserInfoKey] as? Bool ?? false
        if ordinary && !requested {
            tell("Sweep is ready", """
                Right-click a folder in Finder and choose Move Contents to Trash. To clear out repeats, select \
                files or folders and choose Move Duplicates to Trash. On a long menu both sit under Services.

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
        answer(pasteboard) { folders in
            self.report(try Sweeper().sweep(folders))
        }
    }

    /// Named by `NSMessage` in Info.plist.
    @objc func sweepDuplicates(_ pasteboard: NSPasteboard, userData: String, error: AutoreleasingUnsafeMutablePointer<NSString>) {
        answer(pasteboard) { chosen in
            guard let found = try self.search(chosen) else {
                return
            }
            if found.isEmpty {
                self.tell("No duplicates found", "No two files here have the same contents.")
            } else if self.confirms(moving: found) {
                self.report(try Sweeper().move(found.map(\.url)))
            }
        }
    }

    /// Finder is waiting on the service call, and the work needs Finder, so
    /// it has to start after returning. It starts from the run loop rather
    /// than the main queue, which would stay busy until the work is over and
    /// could not tell a waiting dialog that a search has finished.
    private func answer(_ pasteboard: NSPasteboard, with work: @escaping ([URL]) throws -> Void) {
        let chosen = pasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true])
        requested = true

        RunLoop.main.perform {
            do {
                try work(chosen as? [URL] ?? [])
            } catch {
                self.tell("Nothing was moved", error.localizedDescription)
            }
            NSApp.terminate(nil)
        }
    }

    /// Looks for duplicates among `chosen`. A search that takes a while says
    /// so and can be cancelled, which returns nothing.
    private func search(_ chosen: [URL]) throws -> [Duplicate]? {
        let search = Search(among: chosen)
        if !search.finishes(within: Self.patience) {
            search.whenDone {
                if NSApp.modalWindow != nil { NSApp.abortModal() }
            }
            if progress().runModal() == .alertFirstButtonReturn {
                search.cancel()
                return nil
            }
        }
        return try search.found()
    }

    private func progress() -> NSAlert {
        let bar = NSProgressIndicator(frame: NSRect(x: 0, y: 0, width: 228, height: 20))
        bar.style = .bar
        bar.isIndeterminate = true
        bar.startAnimation(nil)

        let alert = dialog("Looking for duplicates…", "")
        alert.accessoryView = bar
        alert.addButton(withTitle: "Cancel")
        return alert
    }

    private func confirms(moving duplicates: [Duplicate]) -> Bool {
        let question = Sweeper.question(about: duplicates)
        let alert = dialog(question.title, question.detail)
        alert.addButton(withTitle: "Move to Trash")
        alert.addButton(withTitle: "Cancel")
        return alert.runModal() == .alertFirstButtonReturn
    }

    private func report(_ outcome: Sweeper.Outcome) {
        if !outcome.left.isEmpty {
            tell(outcome.summary, "They may be locked or in use.")
        }
    }

    private func tell(_ message: String, _ detail: String) {
        dialog(message, detail).runModal()
    }

    private func dialog(_ message: String, _ detail: String) -> NSAlert {
        NSApp.activate(ignoringOtherApps: true)
        let alert = NSAlert()
        alert.messageText = message
        alert.informativeText = detail
        return alert
    }
}

/// A search for duplicates running off the main thread.
private final class Search {
    private var outcome: Result<[Duplicate], Error> = .success([])
    private var work: DispatchWorkItem!

    init(among chosen: [URL]) {
        work = DispatchWorkItem { [weak self] in
            let outcome = Result {
                try Sweeper().duplicates(in: chosen, while: { self?.work.isCancelled == false })
            }
            self?.outcome = outcome
        }
        DispatchQueue.global(qos: .userInitiated).async(execute: work)
    }

    func finishes(within patience: TimeInterval) -> Bool {
        work.wait(timeout: .now() + patience) == .success
    }

    func whenDone(_ then: @escaping () -> Void) {
        work.notify(queue: .main, execute: then)
    }

    func cancel() {
        work.cancel()
    }

    func found() throws -> [Duplicate] {
        try outcome.get()
    }
}
