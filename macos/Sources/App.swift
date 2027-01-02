// The macOS app: window, menus, and stopping the engine on exit.

import SwiftUI

@main
struct MovieTorrentApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate
    @StateObject private var model = AppModel()

    var body: some Scene {
        Window("Movie Torrent", id: "main") {
            MainView(model: model, downloads: model.downloads)
                .frame(minWidth: 760, minHeight: 420)
                .task { await model.start() }
        }
        .defaultSize(width: 1100, height: 700)
        .commands { MenuCommands(model: model) }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationWillTerminate(_ notification: Notification) {
        Engine.stop()
    }
}

private struct MenuCommands: Commands {
    @ObservedObject var model: AppModel

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("Mở thư mục lưu") { model.openOutputDir() }
                .keyboardShortcut("o")
            Button("Đổi thư mục lưu…") { model.pickOutputDir() }
                .keyboardShortcut("o", modifiers: [.command, .shift])
        }
        CommandGroup(after: .textEditing) {
            Button("Tìm phim") { focusSearchField() }
                .keyboardShortcut("f")
        }
        CommandGroup(before: .sidebar) {
            Button("Top 100") { model.runSearch(top100: true) }
                .keyboardShortcut("t")
            Button("Kết quả tìm kiếm") { model.section = .category(model.search.category) }
                .keyboardShortcut("1")
            Button("Đang tải") { model.section = .downloads }
                .keyboardShortcut("2")
            Divider()
        }
    }

    /// SwiftUI can only do this by itself since macOS 15.
    private func focusSearchField() {
        NSApp.keyWindow?.toolbar?.items
            .compactMap { $0 as? NSSearchToolbarItem }
            .first?.beginSearchInteraction()
    }
}
