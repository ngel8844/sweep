import CoreServices
import Foundation

/// A way of moving items to the Trash.
public protocol Trash {
    /// Whether ⌘Z in Finder reverses the move.
    var undoable: Bool { get }

    /// Moves what it can. Items it couldn't move are simply left in place.
    /// Throws `TrashUnavailable` if this route can't be used at all.
    func take(_ items: [URL]) throws
}

public struct TrashUnavailable: Error {
    public init() {}
}

/// Asks Finder to do the move, so it lands on Finder's own undo stack as a
/// single step and gets Finder's sound, progress and prompts for free.
public struct FinderTrash: Trash {
    public let undoable = true

    private static let patience: TimeInterval = 3600
    private static let unreachable: Set<Int> = [
        procNotFound,
        errAEEventNotPermitted,
        errAEEventWouldRequireUserConsent,
    ]

    public init() {}

    public func take(_ items: [URL]) throws {
        // Finder resolves a path through symlinks, so it would act on what a
        // link points to. Links are moved here instead, outside Finder's undo.
        let links = items.filter(\.isSymbolicLink)
        let rest = items.filter { !$0.isSymbolicLink }

        if !rest.isEmpty {
            try askFinder(toDelete: rest)
        }
        DirectTrash().take(links)
    }

    private func askFinder(toDelete items: [URL]) throws {
        let event = NSAppleEventDescriptor(
            eventClass: AEEventClass(kAECoreSuite),
            eventID: AEEventID(kAEDelete),
            targetDescriptor: NSAppleEventDescriptor(bundleIdentifier: "com.apple.finder"),
            returnID: AEReturnID(kAutoGenerateReturnID),
            transactionID: AETransactionID(kAnyTransactionID)
        )
        let list = NSAppleEventDescriptor.list()
        for item in items {
            list.insert(NSAppleEventDescriptor(fileURL: item), at: 0)
        }
        event.setParam(list, forKeyword: keyDirectObject)

        let failure: Int?
        do {
            let reply = try event.sendEvent(options: .waitForReply, timeout: Self.patience)
            failure = reply.paramDescriptor(forKeyword: keyErrorNumber).map { Int($0.int32Value) }
        } catch {
            failure = (error as NSError).code
        }
        if let failure, Self.unreachable.contains(failure) {
            throw TrashUnavailable()
        }
    }
}

/// Moves items without Finder's help. "Put Back" still works, ⌘Z doesn't.
public struct DirectTrash: Trash {
    public let undoable = false

    public init() {}

    public func take(_ items: [URL]) {
        for item in items {
            try? FileManager.default.trashItem(at: item, resultingItemURL: nil)
        }
    }
}
