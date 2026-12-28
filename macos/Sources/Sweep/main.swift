import Foundation

let folders = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }

if folders.isEmpty {
    App.shared.run()
} else {
    exit(Terminal.sweep(folders))
}
