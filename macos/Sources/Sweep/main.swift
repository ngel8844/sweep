import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())

if arguments.isEmpty {
    App.shared.run()
} else {
    exit(Terminal.run(arguments))
}
