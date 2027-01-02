// Calls the Rust core through the C interface in crates/macos.

import Foundation
import MovieTorrentCore

struct Category: Decodable, Hashable, Identifiable {
    let code: Int
    let label: String
    var id: Int { code }
}

struct Torrent: Decodable, Hashable, Identifiable {
    let id: String
    let name: String
    let seeders: Int
    let leechers: Int
    let size: Int
    let sizeText: String
    let added: Int
    /// Empty if unknown.
    let addedText: String
    let username: String
    let magnet: String
    let pageUrl: String
    let posterKey: String?
}

struct Download: Decodable, Equatable, Identifiable {
    enum State: String, Decodable {
        case initializing, downloading, seeding, paused, error
    }

    let id: Int
    let name: String
    let posterKey: String?
    let state: State
    let stateLabel: String
    let fraction: Double
    let progressText: String
    let totalText: String
    let downMbps: Double
    let upMbps: Double
    let peers: Int
    let eta: String?
    let error: String?
}

struct MovieDetails: Decodable {
    let imdbUrl: String
    let title: String
    let year: String
    let rating: String
    let runtime: String
    let genres: [String]
    let director: [String]
    let cast: [String]
    let description: String
    let awards: String
    let isSeries: Bool
}

/// A message from the core, already in Vietnamese.
struct EngineError: LocalizedError {
    let errorDescription: String?
}

enum Engine {
    // MARK: Lifecycle

    /// Blocks until the download engine is ready.
    static func start(outputDir: URL) throws {
        if let error = mt_start(outputDir.path) {
            throw EngineError(errorDescription: take(error))
        }
    }

    /// Saves the torrent list; blocks for at most 3 seconds.
    static func stop() {
        mt_stop()
    }

    // MARK: Immediate

    static func categories() -> [Category] {
        decode(mt_categories())
    }

    static func downloads() -> [Download] {
        decode(mt_downloads())
    }

    // MARK: In the background

    static func search(_ query: String, in category: Category) async throws -> [Torrent] {
        try await call(Request(method: "search", query: query, category: category.code))
    }

    static func top100(in category: Category) async throws -> [Torrent] {
        try await call(Request(method: "top100", category: category.code))
    }

    /// Returns the torrent's name.
    static func add(magnet: String, outputDir: URL) async throws -> String {
        try await call(Request(method: "add", magnet: magnet, outputDir: outputDir.path))
    }

    static func pause(_ id: Int) async throws {
        _ = try await send(Request(method: "pause", id: id))
    }

    static func resume(_ id: Int) async throws {
        _ = try await send(Request(method: "resume", id: id))
    }

    static func remove(_ id: Int, deleteFiles: Bool) async throws {
        _ = try await send(Request(method: "remove", id: id, deleteFiles: deleteFiles))
    }

    /// Small poster; `nil` if the movie has none.
    static func poster(_ key: String) async throws -> Data? {
        try await send(Request(method: "poster", key: key)).data
    }

    /// Details and large poster; `nil` if the movie isn't on IMDb.
    static func details(_ key: String) async throws -> (MovieDetails, Data?)? {
        let reply = try await send(Request(method: "details", key: key))
        let details = try JSONDecoder().decode(Reply<MovieDetails>.self, from: reply.json).ok
        return details.map { ($0, reply.data) }
    }

    // MARK: C interface

    /// Mirrors the `Request` enum in crates/macos/src/lib.rs.
    private struct Request: Encodable {
        let method: String
        var query: String?
        var category: Int?
        var magnet: String?
        var outputDir: String?
        var id: Int?
        var deleteFiles: Bool?
        var key: String?
    }

    private struct Reply<T: Decodable>: Decodable {
        let ok: T?
        let error: String?
    }

    private struct Ignored: Decodable {
        init(from decoder: Decoder) {}
    }

    private typealias RawReply = (json: Data, data: Data?)

    private final class Pending {
        let continuation: CheckedContinuation<RawReply, Never>
        init(_ continuation: CheckedContinuation<RawReply, Never>) { self.continuation = continuation }
    }

    private static func call<T: Decodable>(_ request: Request) async throws -> T {
        let reply = try await send(request)
        guard let value = try JSONDecoder().decode(Reply<T>.self, from: reply.json).ok else {
            throw EngineError(errorDescription: "Dữ liệu trả về không hợp lệ")
        }
        return value
    }

    private static func send(_ request: Request) async throws -> RawReply {
        let request = String(decoding: try JSONEncoder().encode(request), as: UTF8.self)
        let reply = await withCheckedContinuation { continuation in
            let pending = Unmanaged.passRetained(Pending(continuation)).toOpaque()
            mt_call(request, pending) { context, json, data, length in
                let pending = Unmanaged<Pending>.fromOpaque(context).takeRetainedValue()
                let reply = (
                    json: Data(bytes: json, count: strlen(json)),
                    data: length > 0 ? Data(bytes: data, count: length) : nil
                )
                pending.continuation.resume(returning: reply)
            }
        }
        if let error = try JSONDecoder().decode(Reply<Ignored>.self, from: reply.json).error {
            throw EngineError(errorDescription: error)
        }
        return reply
    }

    private static func decode<T: Decodable>(_ json: UnsafeMutablePointer<CChar>) -> [T] {
        defer { mt_free(json) }
        let data = Data(bytesNoCopy: json, count: strlen(json), deallocator: .none)
        return (try? JSONDecoder().decode([T].self, from: data)) ?? []
    }

    private static func take(_ string: UnsafeMutablePointer<CChar>) -> String {
        defer { mt_free(string) }
        return String(cString: string)
    }
}
