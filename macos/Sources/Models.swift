// App state. Search and downloads are separate objects so that the progress refresh doesn't redraw
// the results table.

import AppKit
import SwiftUI

/// What the sidebar selects.
enum Section: Hashable {
    case category(Category)
    case downloads
}

@MainActor
final class AppModel: ObservableObject {
    enum Phase: Equatable {
        case starting, ready
        case failed(String)
    }

    @Published private(set) var phase = Phase.starting
    @Published var section: Section
    @Published private(set) var outputDir: URL
    /// The result of the last action, shown at the bottom of the window.
    @Published var status = "Nhập tên phim rồi nhấn Return để tìm."

    let categories = Engine.categories()
    let search: SearchModel
    let downloads = DownloadsModel()
    let posters = PosterStore()

    init() {
        // The save directory can be given on the command line, as on Ubuntu.
        if let path = CommandLine.arguments.dropFirst().first, !path.hasPrefix("-") {
            outputDir = URL(fileURLWithPath: path)
        } else {
            let downloads = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0]
            outputDir = downloads.appendingPathComponent("MovieTorrent")
        }
        // HD movies.
        let category = categories[2]
        section = .category(category)
        search = SearchModel(category: category)
    }

    func start() async {
        guard phase == .starting else { return }
        let dir = outputDir
        let result = await Task.detached { Result { try Engine.start(outputDir: dir) } }.value
        switch result {
        case .success:
            phase = .ready
            await downloads.refreshForever()
        case .failure(let error):
            phase = .failed(error.localizedDescription)
        }
    }

    // MARK: Actions

    /// Searches, or lists the Top 100 if there is no keyword.
    func runSearch(top100: Bool = false) {
        guard phase == .ready else { return }
        if section == .downloads { section = .category(search.category) }
        Task { status = await search.run(top100: top100) }
    }

    func selected(_ section: Section) {
        guard case .category(let category) = section, category != search.category else { return }
        search.category = category
        runSearch(top100: search.trimmedQuery.isEmpty)
    }

    func download(_ torrent: Torrent) {
        status = "Đang thêm: \(torrent.name)"
        let dir = outputDir
        Task {
            do {
                let name = try await Engine.add(magnet: torrent.magnet, outputDir: dir)
                status = "Đã bắt đầu tải: \(name)"
            } catch {
                status = "Lỗi khi thêm \"\(torrent.name)\": \(error.localizedDescription)"
            }
            downloads.refresh()
        }
    }

    func toggle(_ download: Download) {
        perform {
            switch download.state {
            case .paused, .error: try await Engine.resume(download.id)
            default: try await Engine.pause(download.id)
            }
        }
    }

    func remove(_ download: Download, deleteFiles: Bool) {
        perform { try await Engine.remove(download.id, deleteFiles: deleteFiles) }
    }

    private func perform(_ action: @escaping () async throws -> Void) {
        Task {
            do { try await action() } catch { status = "Lỗi: \(error.localizedDescription)" }
            downloads.refresh()
        }
    }

    func copyMagnet(_ torrent: Torrent) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(torrent.magnet, forType: .string)
        status = "Đã sao chép magnet link."
    }

    func openOutputDir() {
        NSWorkspace.shared.open(outputDir)
    }

    func pickOutputDir() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.directoryURL = outputDir
        panel.prompt = "Chọn"
        guard panel.runModal() == .OK, let dir = panel.url else { return }
        outputDir = dir
        status = "Torrent thêm mới sẽ được lưu vào thư mục vừa chọn."
    }
}

@MainActor
final class SearchModel: ObservableObject {
    @Published var query = ""
    @Published var minSeeders = 1 { didSet { updateRows() } }
    @Published var sortOrder = [KeyPathComparator(\Torrent.seeders, order: .reverse)] { didSet { updateRows() } }
    @Published private(set) var searching = false
    /// Results after filtering and sorting.
    @Published private(set) var rows: [Torrent] = []
    private(set) var results: [Torrent] = [] { didSet { updateRows() } }
    var category: Category
    /// Identifies the latest search: replies to earlier ones are ignored.
    private var latest = 0

    init(category: Category) {
        self.category = category
    }

    var trimmedQuery: String { query.trimmingCharacters(in: .whitespaces) }

    private func updateRows() {
        rows = results.filter { $0.seeders >= minSeeders }.sorted(using: sortOrder)
    }

    /// Returns the status message.
    func run(top100: Bool) async -> String {
        let query = trimmedQuery
        if !top100 && query.isEmpty { return "Hãy nhập từ khoá." }
        latest += 1
        let current = latest
        searching = true
        defer { if current == latest { searching = false } }
        do {
            let found = top100
                ? try await Engine.top100(in: category)
                : try await Engine.search(query, in: category)
            if current == latest { results = found }
            return "Tìm thấy \(results.count) kết quả."
        } catch {
            return "Lỗi tìm kiếm: \(error.localizedDescription)"
        }
    }
}

@MainActor
final class DownloadsModel: ObservableObject {
    @Published private(set) var list: [Download] = []

    var activeCount: Int { list.filter { $0.state == .downloading }.count }

    func refresh() {
        let new = Engine.downloads()
        // Publishing redraws the views, so only do it when something changed.
        if new != list { list = new }
    }

    func refreshForever() async {
        while !Task.isCancelled {
            refresh()
            let busy = list.contains { $0.state == .downloading || $0.state == .initializing }
            try? await Task.sleep(for: .milliseconds(busy ? 500 : 2000))
        }
    }
}

/// Small posters. Kept in memory until the system needs it back.
@MainActor
final class PosterStore {
    private let cache = NSCache<NSString, NSImage>()
    private var loading: [String: Task<Data?, Error>] = [:]
    private var missing = Set<String>()

    func cached(_ key: String) -> NSImage? {
        cache.object(forKey: key as NSString)
    }

    func image(_ key: String) async -> NSImage? {
        if let image = cached(key) { return image }
        if missing.contains(key) { return nil }
        let task = loading[key] ?? Task { try await Engine.poster(key) }
        loading[key] = task
        defer { loading[key] = nil }
        let data: Data?
        // After an error, it is tried again the next time the poster appears.
        do { data = try await task.value } catch { return nil }
        // Another row with the same movie may have got here first.
        if let image = cached(key) { return image }
        guard let image = data.flatMap(NSImage.init(data:)) else {
            missing.insert(key)
            return nil
        }
        cache.setObject(image, forKey: key as NSString)
        return image
    }
}
