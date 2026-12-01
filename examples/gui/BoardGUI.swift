import AppKit
import SwiftUI

struct BoardTask: Decodable, Identifiable {
    let id: UInt64
    let title: String
    let done: Bool
}

struct Board: Decodable {
    let tasks: [BoardTask]
    let revision: Int
}

struct Driver {
    let binary: URL
    let store: URL

    // A fresh child loads the last save on every interaction, including Reload.
    func inspect(after command: [String: Any]? = nil) throws -> Board {
        let child = Process()
        let input = Pipe()
        let output = Pipe()
        child.executableURL = binary
        child.arguments = ["driver"]
        var environment = ProcessInfo.processInfo.environment
        environment["APP_DATA_DIR"] = store.path
        child.environment = environment
        child.standardInput = input
        child.standardOutput = output
        child.standardError = FileHandle.nullDevice
        try child.run()
        defer {
            input.fileHandleForWriting.closeFile()
            child.waitUntilExit()
        }
        var nextID = 0
        func request(_ action: [String: Any]) throws -> [String: Any] {
            nextID += 1
            let frame: [String: Any] = ["schema_version": 1, "id": nextID, "action": action]
            var data = try JSONSerialization.data(withJSONObject: frame)
            data.append(10)
            try input.fileHandleForWriting.write(contentsOf: data)
            var reply = Data()
            while reply.last != 10 {
                let part = output.fileHandleForReading.availableData
                guard !part.isEmpty else { throw DriverError("The Rust driver closed before replying.") }
                reply.append(part)
            }
            guard let envelope = try JSONSerialization.jsonObject(with: reply) as? [String: Any] else {
                throw DriverError("Unrecognized driver reply.")
            }
            if envelope["ok"] as? Bool == false {
                let error = envelope["error"] as? [String: Any]
                throw DriverError(error?["message"] as? String ?? "The driver rejected the request.")
            }
            guard envelope["ok"] as? Bool == true, envelope["id"] as? Int == nextID,
                  let result = envelope["result"] as? [String: Any] else {
                throw DriverError("Unrecognized driver reply.")
            }
            return result
        }
        if FileManager.default.fileExists(atPath: store.appendingPathComponent("board.json").path) {
            _ = try request(["method": "load"])
        }
        if let command {
            _ = try request(["method": "execute", "command": command])
            _ = try request(["method": "save"])
        }
        let state = try request(["method": "inspect"])
        return try JSONDecoder().decode(Board.self, from: JSONSerialization.data(withJSONObject: state))
    }
}

struct DriverError: LocalizedError {
    let errorDescription: String?
    init(_ message: String) { errorDescription = message }
}

struct BoardView: View {
    let driver: Driver
    @State private var board: Board?
    @State private var title = ""
    @State private var failure: String?

    @discardableResult
    private func refresh(_ command: [String: Any]? = nil) -> Bool {
        do {
            board = try driver.inspect(after: command)
            failure = nil
            return true
        } catch {
            failure = error.localizedDescription
            return false
        }
    }

    private func addTask() {
        if refresh(["command": "add", "title": title]) { title = "" }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("Task board").font(.title2.weight(.semibold))
                Spacer()
                Button("Reload") { refresh() }
            }
            HStack {
                TextField("Task title", text: $title).textFieldStyle(.roundedBorder)
                    .accessibilityLabel("Task title").onSubmit(addTask)
                Button("Add task", action: addTask)
                    .disabled(board == nil || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            Divider()
            if let board {
                if board.tasks.isEmpty {
                    Text("No tasks yet").foregroundStyle(.secondary)
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 8) {
                        ForEach(board.tasks) { task in
                            HStack {
                                Text(task.title)
                                Spacer()
                                if task.done {
                                    Label("Completed", systemImage: "checkmark.circle.fill")
                                        .foregroundStyle(.green)
                                } else {
                                    Button("Complete") { refresh(["command": "complete", "id": task.id]) }
                                        .accessibilityLabel("Complete " + task.title)
                                }
                            }
                        }
                    }
                }
                let done = board.tasks.filter { $0.done }.count
                Text("\(done) of \(board.tasks.count) completed · Revision \(board.revision)")
                    .font(.callout).foregroundStyle(.secondary)
            }
            if let failure { Text(failure).foregroundStyle(.red) }
        }
        .padding(20)
        .frame(minWidth: 430, minHeight: 240)
        .onAppear { refresh() }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

@main
struct StarterBoardApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    var body: some Scene {
        WindowGroup("Starter Board Example") {
            if let binary = Bundle.main.url(forAuxiliaryExecutable: "starter-app") {
                let run = Bundle.main.bundleURL.deletingLastPathComponent()
                BoardView(driver: Driver(binary: binary, store: run.appendingPathComponent("board-data")))
            } else {
                Text("The starter-app executable is missing from this app bundle.").padding()
            }
        }
        .defaultSize(width: 480, height: 280)
    }
}
