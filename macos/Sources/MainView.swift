// Window layout: sidebar, toolbar, status bar.

import SwiftUI

struct MainView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var downloads: DownloadsModel

    var body: some View {
        switch model.phase {
        case .starting:
            ProgressView("Đang khởi động…")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .failed(let message):
            EmptyState(icon: "exclamationmark.triangle", title: "Không khởi động được", message: message)
        case .ready:
            content
        }
    }

    private var content: some View {
        NavigationSplitView {
            sidebar.navigationSplitViewColumnWidth(min: 180, ideal: 210, max: 300)
        } detail: {
            VStack(spacing: 0) {
                switch model.section {
                case .category: SearchView(model: model, search: model.search)
                case .downloads: DownloadsView(model: model, downloads: downloads)
                }
                Divider()
                Text(model.status)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 5)
            }
        }
        .onChange(of: model.section) { model.selected($0) }
    }

    private var sidebar: some View {
        List(selection: Binding($model.section)) {
            SwiftUI.Section("Danh mục") {
                ForEach(model.categories) { category in
                    Label(category.label, systemImage: "film").tag(Section.category(category))
                }
            }
            SwiftUI.Section("Torrent") {
                Label("Đang tải", systemImage: "arrow.down.circle")
                    .badge(downloads.activeCount)
                    .tag(Section.downloads)
            }
        }
        .safeAreaInset(edge: .bottom) {
            if !downloads.list.isEmpty {
                let down = downloads.list.reduce(0) { $0 + $1.downMbps }
                let up = downloads.list.reduce(0) { $0 + $1.upMbps }
                Text(String(format: "↓ %.2f   ↑ %.2f MiB/s", down, up))
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(12)
            }
        }
    }
}

private extension Binding where Value == Section? {
    /// The list can clear its selection; the window always shows a section.
    init(_ section: Binding<Section>) {
        self.init(get: { section.wrappedValue }, set: { if let new = $0 { section.wrappedValue = new } })
    }
}

/// `ContentUnavailableView` needs macOS 14.
struct EmptyState<Actions: View>: View {
    let icon: String
    let title: String
    let message: String
    @ViewBuilder var actions: Actions

    var body: some View {
        VStack(spacing: 10) {
            Image(systemName: icon)
                .font(.system(size: 42))
                .foregroundStyle(.tertiary)
            Text(title).font(.title2.bold())
            Text(message)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .textSelection(.enabled)
                .frame(maxWidth: 380)
            actions.padding(.top, 6)
        }
        .padding()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

extension EmptyState where Actions == EmptyView {
    init(icon: String, title: String, message: String) {
        self.init(icon: icon, title: title, message: message) { EmptyView() }
    }
}

/// Small poster of a movie, loaded when it appears.
struct PosterView: View {
    let key: String?
    let store: PosterStore
    let size: CGSize
    @State private var image: NSImage?

    var body: some View {
        PosterImage(image: image ?? key.flatMap(store.cached), size: size)
            .task(id: key) {
                image = nil
                if let key { image = await store.image(key) }
            }
    }
}

struct PosterImage: View {
    let image: NSImage?
    let size: CGSize

    var body: some View {
        ZStack {
            if let image {
                Image(nsImage: image).resizable().aspectRatio(contentMode: .fill)
            } else {
                Rectangle().fill(.quaternary)
                Image(systemName: "film").foregroundStyle(.tertiary)
            }
        }
        .frame(width: size.width, height: size.height)
        .clipShape(RoundedRectangle(cornerRadius: 4))
        .accessibilityHidden(true)
    }
}
