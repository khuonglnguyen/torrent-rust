// List of torrents being downloaded.

import SwiftUI

struct DownloadsView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var downloads: DownloadsModel
    @State private var detail: DetailSheet.Item?
    @State private var removing: Download?

    var body: some View {
        content
            .navigationTitle("Đang tải")
            .navigationSubtitle((model.outputDir.path as NSString).abbreviatingWithTildeInPath)
            .toolbar {
                ToolbarItemGroup {
                    Button { model.openOutputDir() } label: { Label("Mở thư mục", systemImage: "folder") }
                        .help("Mở thư mục lưu")
                    Button { model.pickOutputDir() } label: { Label("Đổi thư mục…", systemImage: "folder.badge.gearshape") }
                        .help("Đổi thư mục lưu")
                }
            }
            .sheet(item: $detail) { DetailSheet(item: $0, model: model) }
            .confirmationDialog(
                "Xoá torrent này?",
                isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                presenting: removing
            ) { download in
                Button("Xoá cả file đã tải", role: .destructive) { model.remove(download, deleteFiles: true) }
                Button("Chỉ xoá khỏi danh sách") { model.remove(download, deleteFiles: false) }
                Button("Huỷ", role: .cancel) {}
            } message: { Text($0.name) }
    }

    @ViewBuilder private var content: some View {
        if downloads.list.isEmpty {
            EmptyState(
                icon: "tray.and.arrow.down",
                title: "Chưa có torrent nào",
                message: "Chọn một danh mục, tìm phim rồi bấm nút tải ở một kết quả để bắt đầu."
            )
        } else {
            List(downloads.list) { download in
                DownloadRow(
                    download: download,
                    posters: model.posters,
                    toggle: { model.toggle(download) },
                    remove: { removing = download }
                )
                .contentShape(Rectangle())
                .onTapGesture(count: 2) { open(download) }
                .contextMenu {
                    Button("Xem chi tiết") { open(download) }
                    Button(download.isStopped ? "Tiếp tục" : "Tạm dừng") { model.toggle(download) }
                    Divider()
                    Button("Xoá…", role: .destructive) { removing = download }
                }
            }
        }
    }

    private func open(_ download: Download) {
        detail = .init(name: download.name, posterKey: download.posterKey, torrent: nil)
    }
}

private extension Download {
    var isStopped: Bool { state == .paused || state == .error }

    var color: Color {
        switch state {
        case .initializing: .orange
        case .downloading: .accentColor
        case .seeding: .green
        case .paused: .gray
        case .error: .red
        }
    }

    var summary: String {
        var parts = [
            "\(progressText) / \(totalText) (\(String(format: "%.1f", fraction * 100))%)",
            String(format: "↓ %.2f  ↑ %.2f MiB/s", downMbps, upMbps),
            "\(peers) peer",
        ]
        if let eta { parts.append("còn \(eta)") }
        return parts.joined(separator: "  ·  ")
    }
}

private struct DownloadRow: View {
    let download: Download
    let posters: PosterStore
    let toggle: () -> Void
    let remove: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            PosterView(key: download.posterKey, store: posters, size: CGSize(width: 40, height: 60))
            VStack(alignment: .leading, spacing: 5) {
                Text(download.name).fontWeight(.semibold).lineLimit(1).truncationMode(.middle).help(download.name)
                ProgressView(value: min(max(download.fraction, 0), 1)).tint(download.color)
                HStack(spacing: 6) {
                    Text(download.stateLabel).foregroundStyle(download.color)
                    Text(download.summary).foregroundStyle(.secondary).monospacedDigit()
                }
                .font(.callout)
                .lineLimit(1)
                if let error = download.error {
                    Text(error).font(.callout).foregroundStyle(.red).textSelection(.enabled)
                }
            }
            Button(action: toggle) {
                Image(systemName: download.isStopped ? "play.fill" : "pause.fill").frame(width: 18)
            }
            .help(download.isStopped ? "Tiếp tục" : "Tạm dừng")
            .accessibilityLabel(download.isStopped ? "Tiếp tục" : "Tạm dừng")
            Button(action: remove) { Image(systemName: "trash") }
                .help("Xoá khỏi danh sách")
                .accessibilityLabel("Xoá")
        }
        .buttonStyle(.borderless)
        .padding(.vertical, 6)
    }
}
