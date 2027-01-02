// Search results.

import SwiftUI

struct SearchView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var search: SearchModel
    @State private var selection: Torrent.ID?
    @State private var detail: DetailSheet.Item?

    var body: some View {
        content
            .navigationTitle(search.category.label)
            .navigationSubtitle(search.results.isEmpty ? "" : "\(search.rows.count) / \(search.results.count) kết quả")
            .searchable(text: $search.query, placement: .toolbar, prompt: "Tìm phim, ví dụ: Interstellar 2014")
            .onSubmit(of: .search) { model.runSearch() }
            .toolbar {
                ToolbarItemGroup {
                    if search.searching { ProgressView().controlSize(.small) }
                    Picker("Seed tối thiểu", selection: $search.minSeeders) {
                        ForEach([0, 1, 5, 10, 50, 100], id: \.self) { Text("Seed ≥ \($0)").tag($0) }
                    }
                    .help("Số seeder tối thiểu")
                    Button("Top 100") { model.runSearch(top100: true) }
                        .help("Top 100 – \(search.category.label)")
                }
            }
            .sheet(item: $detail) { DetailSheet(item: $0, model: model) }
    }

    @ViewBuilder private var content: some View {
        if !search.rows.isEmpty {
            table
        } else if search.searching {
            ProgressView("Đang tìm…").frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if !search.results.isEmpty {
            EmptyState(
                icon: "line.3.horizontal.decrease.circle",
                title: "Không có kết quả phù hợp",
                message: "Cả \(search.results.count) kết quả đều có ít seeder hơn mức đã chọn."
            )
        } else {
            EmptyState(
                icon: "film.stack",
                title: "Tìm phim để bắt đầu",
                message: "Nhập tên phim ở ô tìm kiếm rồi nhấn Return, hoặc chọn một danh mục ở thanh bên."
            ) {
                Button("Xem Top 100") { model.runSearch(top100: true) }
            }
        }
    }

    private var table: some View {
        Table(search.rows, selection: $selection, sortOrder: $search.sortOrder) {
            TableColumn("Tên", value: \.name) { torrent in
                HStack(spacing: 10) {
                    PosterView(key: torrent.posterKey, store: model.posters, size: CGSize(width: 32, height: 48))
                    Text(torrent.name).lineLimit(2).help(torrent.name)
                }
            }
            .width(min: 200, ideal: 480)
            TableColumn("Dung lượng", value: \.size) { number($0.sizeText) }
                .width(min: 70, ideal: 85)
            TableColumn("Seed", value: \.seeders) { torrent in
                number("\(torrent.seeders)").foregroundStyle(seedColor(torrent.seeders)).fontWeight(.semibold)
            }
            .width(min: 45, ideal: 55)
            TableColumn("Leech", value: \.leechers) { number("\($0.leechers)") }
                .width(min: 45, ideal: 55)
            TableColumn("Ngày đăng", value: \.added) { number($0.addedText) }
                .width(min: 75, ideal: 85)
            TableColumn("") { torrent in
                Button { model.download(torrent) } label: { Image(systemName: "arrow.down.circle") }
                    .buttonStyle(.borderless)
                    .help("Tải")
                    .accessibilityLabel("Tải \(torrent.name)")
            }
            .width(28)
        }
        .contextMenu(forSelectionType: Torrent.ID.self) { ids in
            if let torrent = torrent(ids) {
                Button("Tải") { model.download(torrent) }
                Button("Xem chi tiết") { open(torrent) }
                Divider()
                Button("Sao chép magnet link") { model.copyMagnet(torrent) }
                if let url = URL(string: torrent.pageUrl) { Link("Mở trang torrent", destination: url) }
            }
        } primaryAction: { ids in
            if let torrent = torrent(ids) { open(torrent) }
        }
    }

    private func torrent(_ ids: Set<Torrent.ID>) -> Torrent? {
        search.rows.first { ids.contains($0.id) }
    }

    private func open(_ torrent: Torrent) {
        detail = .init(name: torrent.name, posterKey: torrent.posterKey, torrent: torrent)
    }

    private func number(_ text: String) -> some View {
        Text(text).monospacedDigit().frame(maxWidth: .infinity, alignment: .trailing)
    }
}

func seedColor(_ seeders: Int) -> Color {
    switch seeders {
    case ..<5: .red
    case ..<50: .orange
    default: .green
    }
}
