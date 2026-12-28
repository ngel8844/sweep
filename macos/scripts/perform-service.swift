// Picks an item from the Services menu for a folder, the way Finder does.
//
//   swift perform-service.swift "Move Contents to Trash" ~/some/folder

import AppKit

let service = CommandLine.arguments[1]
let folder = URL(fileURLWithPath: CommandLine.arguments[2])

let pasteboard = NSPasteboard.withUniqueName()
pasteboard.writeObjects([folder as NSURL])

// A freshly installed service takes a moment to show up.
let deadline = Date().addingTimeInterval(30)
while !NSPerformService(service, pasteboard) {
    guard Date() < deadline else {
        exit(EXIT_FAILURE)
    }
    sleep(1)
}
