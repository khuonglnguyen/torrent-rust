// Movie details.

import SwiftUI

struct DetailSheet: View {
    struct Item: Identifiable {
        let name: String
        let posterKey: String?
        /// `nil` when opened from the downloads list.
        let torrent: Torrent?
        var id: String { torrent?.id ?? name }
    }

    private enum Phase {
        case loading, missing
        case ready(MovieDetails)
        case failed(String)
    }

    let item: Item
    let model: AppModel
    @State private var phase = Phase.loading
    @State private var poster: NSImage?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 18) {
                // Until the large poster is available, use the small one already loaded.
                PosterImage(image: poster ?? item.posterKey.flatMap(model.posters.cached), size: CGSize(width: 200, height: 296))
                VStack(alignment: .leading, spacing: 8) { info }
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let torrent = item.torrent {
                Divider()
                torrentInfo(torrent)
            }
            buttons
        }
        .padding(20)
        .frame(width: 640)
        .task { await load() }
    }

    private func load() async {
        guard let key = item.posterKey else {
            phase = .missing
            return
        }
        do {
            if let (details, data) = try await Engine.details(key) {
                poster = data.flatMap(NSImage.init(data:))
                phase = .ready(details)
            } else {
                phase = .missing
            }
        } catch {
            phase = .failed(error.localizedDescription)
        }
    }

    @ViewBuilder private var info: some View {
        switch phase {
        case .loading:
            Text(item.name).font(.headline)
            HStack {
                ProgressView().controlSize(.small)
                Text("Đang tải thông tin phim…").foregroundStyle(.secondary)
            }
        case .missing:
            Text(item.name).font(.headline)
            Text("Không tìm thấy thông tin phim này trên IMDb.").foregroundStyle(.secondary)
        case .failed(let message):
            Text(item.name).font(.headline)
            Text("Không tải được thông tin: \(message)").foregroundStyle(.red)
        case .ready(let details):
            movie(details)
        }
    }

    @ViewBuilder private func movie(_ details: MovieDetails) -> some View {
        Text(details.title).font(.title2.bold()).textSelection(.enabled)
        HStack(spacing: 8) {
            if !details.rating.isEmpty {
                Label(details.rating, systemImage: "star.fill").foregroundStyle(.orange).fontWeight(.semibold)
            }
            Text([details.year, details.isSeries ? "Phim bộ" : "Phim lẻ", details.runtime]
                .filter { !$0.isEmpty }.joined(separator: "  ·  "))
                .foregroundStyle(.secondary)
        }
        if !details.genres.isEmpty {
            Text(details.genres.joined(separator: ", ")).foregroundStyle(.tint)
        }
        ScrollView {
            Text(details.description.isEmpty ? "Chưa có mô tả." : details.description)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxHeight: 120)
        .fixedSize(horizontal: false, vertical: true)
        row("Đạo diễn", details.director.joined(separator: ", "))
        row("Diễn viên", details.cast.joined(separator: ", "))
        row("Giải thưởng", details.awards)
    }

    @ViewBuilder private func row(_ title: String, _ value: String) -> some View {
        if !value.isEmpty {
            (Text("\(title): ").foregroundColor(.secondary) + Text(value)).font(.callout).lineLimit(3)
        }
    }

    private func torrentInfo(_ torrent: Torrent) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(torrent.name).textSelection(.enabled)
            HStack(spacing: 6) {
                Text(torrent.sizeText)
                Text("·  \(torrent.seeders) seed").foregroundStyle(seedColor(torrent.seeders))
                Text("·  \(torrent.leechers) leech")
                if !torrent.username.isEmpty { Text("·  \(torrent.username)") }
                if !torrent.addedText.isEmpty { Text("·  \(torrent.addedText)") }
            }
            .font(.callout)
            .foregroundStyle(.secondary)
        }
    }

    private var buttons: some View {
        HStack {
            if case .ready(let details) = phase, let url = URL(string: details.imdbUrl) {
                Link("IMDb", destination: url).buttonStyle(.bordered)
            }
            if let torrent = item.torrent {
                if let url = URL(string: torrent.pageUrl) {
                    Link("Trang torrent", destination: url).buttonStyle(.bordered)
                }
                Button("Sao chép magnet") { model.copyMagnet(torrent) }
            }
            Spacer()
            Button("Đóng", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
            if let torrent = item.torrent {
                Button("Tải") {
                    model.download(torrent)
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
            }
        }
    }
}
