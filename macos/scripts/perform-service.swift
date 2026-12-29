// Picks an item from the Services menu for files and folders, the way Finder does.
//
//   swift perform-service.swift "Move Contents to Trash" ~/some/folder

import AppKit

let service = CommandLine.arguments[1]
let chosen = CommandLine.arguments.dropFirst(2).map { URL(fileURLWithPath: $0) as NSURL }

let pasteboard = NSPasteboard.withUniqueName()
pasteboard.writeObjects(chosen)

// A freshly installed service takes a moment to show up.
let deadline = Date().addingTimeInterval(30)
while !NSPerformService(service, pasteboard) {
    guard Date() < deadline else {
        exit(EXIT_FAILURE)
    }
    sleep(1)
}
