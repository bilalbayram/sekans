import Foundation
#if canImport(UIKit)
import UIKit
#endif
#if canImport(os)
import os
#endif

// MARK: - Wire Models

public struct SekansSourceEntry: Codable, Sendable, Equatable {
    public let viewName: String
    public let file: String
    public let line: UInt
    public let props: [String: String]

    public init(viewName: String, file: String, line: UInt, props: [String: String] = [:]) {
        self.viewName = viewName
        self.file = file
        self.line = line
        self.props = props
    }

    enum CodingKeys: String, CodingKey {
        case viewName = "view_name"
        case file
        case line
        case props
    }
}

public struct SekansNetworkEvent: Codable, Sendable, Equatable {
    public let type: String
    public let method: String
    public let url: String
    public let status: Int
    public let ok: Bool
    public let durationMs: UInt64
    public let errorBody: String?
    public let errorBodyTruncated: Bool
    public let screenID: String?

    public init(
        method: String,
        url: String,
        status: Int,
        ok: Bool,
        durationMs: UInt64,
        errorBody: String? = nil,
        errorBodyTruncated: Bool = false,
        screenID: String? = nil
    ) {
        self.type = "network"
        self.method = method
        self.url = url
        self.status = status
        self.ok = ok
        self.durationMs = durationMs
        self.errorBody = errorBody
        self.errorBodyTruncated = errorBodyTruncated
        self.screenID = screenID
    }

    enum CodingKeys: String, CodingKey {
        case type
        case method
        case url
        case status
        case ok
        case durationMs = "duration_ms"
        case errorBody = "error_body"
        case errorBodyTruncated = "error_body_truncated"
        case screenID = "screen_id"
    }
}

public enum SekansIncomingCommand: Equatable, Sendable {
    case navigate(screenID: String?, path: String)
    case reload
    case pong
}

struct SekansHelloPayload: Codable, Sendable, Equatable {
    let type: String
    let bundleID: String?
    let deviceName: String
    let routes: [String]

    init(bundleID: String?, deviceName: String, routes: [String]) {
        self.type = "hello"
        self.bundleID = bundleID
        self.deviceName = deviceName
        self.routes = routes
    }

    enum CodingKeys: String, CodingKey {
        case type
        case bundleID = "bundle_id"
        case deviceName = "device_name"
        case routes
    }
}

struct SekansRouteChangedPayload: Codable, Sendable, Equatable {
    let type: String
    let path: String
    let screenID: String?

    init(path: String, screenID: String?) {
        self.type = "route_changed"
        self.path = path
        self.screenID = screenID
    }

    enum CodingKeys: String, CodingKey {
        case type
        case path
        case screenID = "screen_id"
    }
}

struct SekansSourceMapPayload: Codable, Sendable, Equatable {
    let type: String
    let entries: [String: SekansSourceEntry]

    init(entries: [String: SekansSourceEntry]) {
        self.type = "source_map"
        self.entries = entries
    }
}

struct SekansErrorPayload: Codable, Sendable, Equatable {
    let type: String
    let kind: String
    let message: String
    let source: String?
    let screenID: String?

    init(message: String, source: String?, kind: String = "ios_error", screenID: String? = nil) {
        self.type = "error"
        self.kind = kind
        self.message = message
        self.source = source
        self.screenID = screenID
    }

    enum CodingKeys: String, CodingKey {
        case type
        case kind
        case message
        case source
        case screenID = "screen_id"
    }
}

struct SekansBreadcrumbPayload: Codable, Sendable, Equatable {
    let type: String
    let kind: String
    let label: String
    let screenID: String?

    init(label: String, kind: String, screenID: String? = nil) {
        self.type = "breadcrumb"
        self.kind = kind
        self.label = label
        self.screenID = screenID
    }

    enum CodingKeys: String, CodingKey {
        case type
        case kind
        case label
        case screenID = "screen_id"
    }
}

struct SekansIncomingWireEnvelope: Decodable, Sendable {
    let type: String
    let screenID: String?
    let path: String?

    enum CodingKeys: String, CodingKey {
        case type
        case screenID = "screen_id"
        case path
    }
}

// MARK: - Public Sekans Facade

public enum Sekans {
    /// Converts a Sekans Studio HTTP or WebSocket URL into the `/api/ios/bridge` WebSocket URL.
    public static func makeBridgeWebSocketURL(from studioURL: URL) -> URL? {
        guard var comps = URLComponents(url: studioURL, resolvingAgainstBaseURL: false) else {
            return nil
        }
        switch comps.scheme?.lowercased() {
        case "https":
            comps.scheme = "wss"
        case "wss":
            comps.scheme = "wss"
        default:
            comps.scheme = "ws"
        }
        if comps.path.isEmpty || comps.path == "/" {
            comps.path = "/api/ios/bridge"
        }
        return comps.url
    }

    /// Decodes a JSON message sent from Sekans Studio over `/api/ios/bridge`.
    public static func decodeIncomingCommand(from data: Data) -> SekansIncomingCommand? {
        guard let envelope = try? JSONDecoder().decode(SekansIncomingWireEnvelope.self, from: data) else {
            return nil
        }
        switch envelope.type {
        case "navigate":
            return .navigate(screenID: envelope.screenID, path: envelope.path ?? "/")
        case "reload":
            return .reload
        case "pong":
            return .pong
        default:
            return nil
        }
    }

    #if DEBUG

    public static func start(
        studioURL: URL = URL(string: "http://127.0.0.1:7777")!,
        bundleID: String? = Bundle.main.bundleIdentifier,
        captureNetwork: Bool = true,
        captureResponseBody: Bool = false
    ) {
        SekansRuntime.shared.configure(
            studioURL: studioURL,
            bundleID: bundleID,
            captureNetwork: captureNetwork,
            captureResponseBody: captureResponseBody
        )
    }

    public static func stop() {
        SekansRuntime.shared.stop()
    }

    /// Configures a custom `URLSessionConfiguration` to report network traffic to Sekans Studio in DEBUG builds.
    public static func configureSession(_ configuration: URLSessionConfiguration) {
        var classes = configuration.protocolClasses ?? []
        if !classes.contains(where: { $0 == SekansURLProtocol.self }) {
            classes.insert(SekansURLProtocol.self, at: 0)
            configuration.protocolClasses = classes
        }
    }

    /// Registers (or replaces by `id`) a navigation handler invoked on `@MainActor` when Sekans Studio navigates to a route.
    public static func onNavigate(
        id: String = "default",
        _ handler: @MainActor @escaping @Sendable (String) -> Void
    ) {
        SekansRuntime.shared.setNavigateHandler(id: id, handler)
    }

    /// Removes a previously registered navigation handler by `id`.
    public static func removeNavigateHandler(id: String = "default") {
        SekansRuntime.shared.removeNavigateHandler(id: id)
    }

    public static func reportRoute(_ path: String, screenID: String? = nil) {
        SekansRuntime.shared.reportRoute(path, screenID: screenID)
    }

    public static func registerSource(
        id: String,
        viewName: String,
        file: String,
        line: UInt,
        props: [String: String] = [:]
    ) {
        SekansRuntime.shared.registerSource(
            id: id,
            entry: SekansSourceEntry(viewName: viewName, file: file, line: line, props: props)
        )
    }

    public static func logError(_ message: String, source: String? = nil) {
        SekansRuntime.shared.logError(message, source: source)
    }

    public static func breadcrumb(_ label: String, kind: String = "action") {
        SekansRuntime.shared.breadcrumb(label, kind: kind)
    }

    /// Returns a snapshot of currently registered SwiftUI view sources (DEBUG / testing).
    public static func registeredSources() -> [String: SekansSourceEntry] {
        SekansRuntime.shared.sourcesSnapshot()
    }

    /// Processes a raw incoming bridge JSON payload (also used by unit tests).
    static func handleIncomingMessageData(_ data: Data) async {
        await SekansRuntime.shared.handleIncomingMessageData(data)
    }

    /// Resets internal runtime state between tests.
    static func resetForTesting() {
        SekansRuntime.shared.reset()
    }

    #else

    public static func start(
        studioURL: URL = URL(string: "http://127.0.0.1:7777")!,
        bundleID: String? = Bundle.main.bundleIdentifier,
        captureNetwork: Bool = true,
        captureResponseBody: Bool = false
    ) {}

    public static func stop() {}

    public static func configureSession(_ configuration: URLSessionConfiguration) {}

    public static func onNavigate(
        id: String = "default",
        _ handler: @MainActor @escaping @Sendable (String) -> Void
    ) {}

    public static func removeNavigateHandler(id: String = "default") {}

    public static func reportRoute(_ path: String, screenID: String? = nil) {}

    public static func registerSource(
        id: String,
        viewName: String,
        file: String,
        line: UInt,
        props: [String: String] = [:]
    ) {}

    public static func logError(_ message: String, source: String? = nil) {}

    public static func breadcrumb(_ label: String, kind: String = "action") {}

    #endif
}

// MARK: - DEBUG Runtime & WebSocket Bridge

#if DEBUG

final class SekansRuntime: Sendable {
    static let shared = SekansRuntime()
    static let maxRegisteredSources = 2000

    private struct RuntimeState: Sendable {
        var studioURL: URL = URL(string: "http://127.0.0.1:7777")!
        var bundleID: String?
        var currentRoute: String = "/"
        var currentScreenID: String?
        var knownRoutes: [String] = []
        var sources: [String: SekansSourceEntry] = [:]
        var navigateHandlers: [String: @MainActor @Sendable (String) -> Void] = [:]
        var lifecycleGeneration: UInt64 = 0
    }

    private let lock = OSAllocatedUnfairLock(initialState: RuntimeState())
    private let transport = SekansBridgeTransport()

    private init() {}

    func configure(studioURL: URL, bundleID: String?, captureNetwork: Bool, captureResponseBody: Bool) {
        let gen = lock.withLock { state -> UInt64 in
            state.studioURL = studioURL
            state.bundleID = bundleID
            state.lifecycleGeneration &+= 1
            return state.lifecycleGeneration
        }
        if captureNetwork {
            SekansURLProtocol.install(studioURL: studioURL, captureResponseBody: captureResponseBody)
        } else {
            SekansURLProtocol.uninstall()
        }
        guard let wsURL = Sekans.makeBridgeWebSocketURL(from: studioURL) else {
            return
        }
        Task { [transport] in
            await transport.start(url: wsURL, generation: gen)
        }
    }

    func stop() {
        let gen = lock.withLock { state -> UInt64 in
            state.lifecycleGeneration &+= 1
            return state.lifecycleGeneration
        }
        SekansURLProtocol.uninstall()
        Task { [transport] in
            await transport.stop(generation: gen)
        }
    }

    func setNavigateHandler(id: String, _ handler: @MainActor @escaping @Sendable (String) -> Void) {
        lock.withLock { state in
            state.navigateHandlers[id] = handler
        }
    }

    func removeNavigateHandler(id: String) {
        lock.withLock { state in
            _ = state.navigateHandlers.removeValue(forKey: id)
        }
    }

    private static func sanitizeRoute(_ raw: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "/" }
        if let url = URL(string: trimmed), url.scheme != nil {
            return SekansURLProtocol.sanitizedURLString(from: url)
        }
        let prefix = trimmed.prefix { $0 != "?" && $0 != "#" }
        return prefix.isEmpty ? "/" : String(prefix)
    }

    func reportRoute(_ path: String, screenID: String?) {
        let cleanPath = Self.sanitizeRoute(path)
        lock.withLock { state in
            state.currentRoute = cleanPath
            state.currentScreenID = screenID
            if !state.knownRoutes.contains(cleanPath) && state.knownRoutes.count < 200 {
                state.knownRoutes.append(cleanPath)
            }
        }
        enqueueEncodable(SekansRouteChangedPayload(path: cleanPath, screenID: screenID))
    }

    func registerSource(id: String, entry: SekansSourceEntry) {
        let accepted = lock.withLock { state -> Bool in
            if state.sources.count >= Self.maxRegisteredSources && state.sources[id] == nil {
                return false
            }
            state.sources[id] = entry
            return true
        }
        if accepted {
            enqueueEncodable(SekansSourceMapPayload(entries: [id: entry]))
        }
    }

    func logError(_ message: String, source: String?) {
        let sid = lock.withLock { $0.currentScreenID }
        enqueueEncodable(SekansErrorPayload(message: message, source: source, screenID: sid))
    }

    func breadcrumb(_ label: String, kind: String) {
        let sid = lock.withLock { $0.currentScreenID }
        enqueueEncodable(SekansBreadcrumbPayload(label: label, kind: kind, screenID: sid))
    }

    func reportNetwork(_ event: SekansNetworkEvent) {
        let sid = event.screenID ?? lock.withLock { $0.currentScreenID }
        let stamped = SekansNetworkEvent(
            method: event.method,
            url: event.url,
            status: event.status,
            ok: event.ok,
            durationMs: event.durationMs,
            errorBody: event.errorBody,
            errorBodyTruncated: event.errorBodyTruncated,
            screenID: sid
        )
        enqueueEncodable(stamped)
    }

    func sourcesSnapshot() -> [String: SekansSourceEntry] {
        lock.withLock { $0.sources }
    }

    func reset() {
        SekansURLProtocol.uninstall()
        let gen = lock.withLock { state -> UInt64 in
            state.currentRoute = "/"
            state.currentScreenID = nil
            state.knownRoutes.removeAll()
            state.sources.removeAll()
            state.navigateHandlers.removeAll()
            state.lifecycleGeneration &+= 1
            return state.lifecycleGeneration
        }
        Task { [transport] in
            await transport.stop(generation: gen)
        }
    }

    func buildInitialSyncPayloads() -> [String] {
        let snapshot = lock.withLock { state in
            (state.bundleID, state.knownRoutes, state.sources, state.currentRoute, state.currentScreenID)
        }
        var out: [String] = []
        let hello = SekansHelloPayload(
            bundleID: snapshot.0,
            deviceName: Self.currentDeviceName(),
            routes: snapshot.1
        )
        if let str = Self.encodeJSONString(hello) {
            out.append(str)
        }
        if !snapshot.2.isEmpty {
            // Chunk source_map frames to <= 128 entries so we stay well below server's
            // 256-entry per-message limit and 256 KB WebSocket frame limit.
            let chunkSize = 128
            let pairs = Array(snapshot.2)
            var idx = 0
            while idx < pairs.count {
                let end = min(idx + chunkSize, pairs.count)
                var batch: [String: SekansSourceEntry] = [:]
                batch.reserveCapacity(end - idx)
                for i in idx..<end {
                    batch[pairs[i].key] = pairs[i].value
                }
                if let str = Self.encodeJSONString(SekansSourceMapPayload(entries: batch)) {
                    out.append(str)
                }
                idx = end
            }
        }
        if let str = Self.encodeJSONString(
            SekansRouteChangedPayload(path: snapshot.3, screenID: snapshot.4)
        ) {
            out.append(str)
        }
        return out
    }

    func handleIncomingMessageData(_ data: Data) async {
        guard let cmd = Sekans.decodeIncomingCommand(from: data) else {
            return
        }
        switch cmd {
        case .navigate(_, let path):
            let handlers = lock.withLock { Array($0.navigateHandlers.values) }
            await MainActor.run {
                for handler in handlers {
                    handler(path)
                }
            }
        case .reload:
            let payloads = buildInitialSyncPayloads()
            for p in payloads {
                await transport.send(text: p)
            }
        case .pong:
            break
        }
    }

    private func enqueueEncodable<T: Encodable & Sendable>(_ value: T) {
        guard let text = Self.encodeJSONString(value) else { return }
        Task { [transport] in
            await transport.send(text: text)
        }
    }

    static func encodeJSONString<T: Encodable>(_ value: T) -> String? {
        guard let data = try? JSONEncoder().encode(value) else { return nil }
        return String(data: data, encoding: .utf8)
    }

    private static func currentDeviceName() -> String {
        #if canImport(UIKit) && !os(watchOS)
        return ProcessInfo.processInfo.environment["SIMULATOR_DEVICE_NAME"] ?? "iOS Device"
        #else
        return Host.current().localizedName ?? "macOS"
        #endif
    }
}

private actor SekansBridgeTransport {
    private static let maxPendingMessages = 100

    private var appliedGeneration: UInt64 = 0
    private var loopTask: Task<Void, Never>?
    private var socketTask: URLSessionWebSocketTask?
    private var isConnected = false
    private var pendingMessages: [String] = []
    private let session: URLSession

    init() {
        let config = URLSessionConfiguration.ephemeral
        config.waitsForConnectivity = false
        self.session = URLSession(configuration: config)
    }

    func start(url: URL, generation: UInt64) {
        guard generation >= appliedGeneration else { return }
        appliedGeneration = generation
        cancelCurrentConnection()
        self.loopTask = Task { [weak self] in
            await self?.runReconnectLoop(url: url, generation: generation)
        }
    }

    func stop(generation: UInt64) {
        guard generation >= appliedGeneration else { return }
        appliedGeneration = generation
        cancelCurrentConnection()
    }

    private func cancelCurrentConnection() {
        loopTask?.cancel()
        loopTask = nil
        socketTask?.cancel(with: .normalClosure, reason: nil)
        socketTask = nil
        isConnected = false
    }

    func send(text: String) async {
        if isConnected, let socket = socketTask {
            do {
                try await socket.send(.string(text))
                return
            } catch {
                if self.socketTask === socket {
                    self.isConnected = false
                }
            }
        }
        appendPending(text)
    }

    private func appendPending(_ text: String) {
        pendingMessages.append(text)
        if pendingMessages.count > Self.maxPendingMessages {
            pendingMessages.removeFirst(pendingMessages.count - Self.maxPendingMessages)
        }
    }

    private func runReconnectLoop(url: URL, generation: UInt64) async {
        var backoffSeconds: UInt64 = 1
        while !Task.isCancelled && generation == appliedGeneration {
            let task = session.webSocketTask(with: url)
            self.socketTask = task
            self.isConnected = false
            task.resume()

            // Send initial hello + source map + current route BEFORE marking connected
            // so concurrent send() calls cannot interleave ahead of hello.
            let initial = SekansRuntime.shared.buildInitialSyncPayloads()
            var connectedOK = true
            for msg in initial {
                do {
                    try await task.send(.string(msg))
                } catch {
                    connectedOK = false
                    break
                }
            }

            if connectedOK && self.socketTask === task && generation == appliedGeneration {
                connectedOK = await flushPending(on: task, generation: generation)
            }

            if connectedOK && self.socketTask === task && generation == appliedGeneration {
                backoffSeconds = 1
                self.isConnected = true
                await receiveLoop(on: task)
            }

            if self.socketTask === task {
                self.isConnected = false
                self.socketTask = nil
            }
            task.cancel(with: .goingAway, reason: nil)

            guard !Task.isCancelled && generation == appliedGeneration else { break }
            try? await Task.sleep(nanoseconds: backoffSeconds * 1_000_000_000)
            backoffSeconds = min(backoffSeconds * 2, 8)
        }
    }

    private func flushPending(on task: URLSessionWebSocketTask, generation: UInt64) async -> Bool {
        while !pendingMessages.isEmpty {
            guard !Task.isCancelled && self.socketTask === task && generation == appliedGeneration else {
                return false
            }
            let queued = pendingMessages
            pendingMessages.removeAll()
            for (index, msg) in queued.enumerated() {
                guard !Task.isCancelled && self.socketTask === task && generation == appliedGeneration else {
                    let unsent = Array(queued[index...])
                    let merged = unsent + pendingMessages
                    pendingMessages = merged.count > Self.maxPendingMessages
                        ? Array(merged.suffix(Self.maxPendingMessages))
                        : merged
                    return false
                }
                do {
                    try await task.send(.string(msg))
                } catch {
                    // Re-insert ALL unsent items (index..<queued.count) preserving order, clamped to maxPendingMessages
                    let unsent = Array(queued[index...])
                    let merged = unsent + pendingMessages
                    pendingMessages = merged.count > Self.maxPendingMessages
                        ? Array(merged.suffix(Self.maxPendingMessages))
                        : merged
                    return false
                }
            }
        }
        return true
    }

    private func receiveLoop(on task: URLSessionWebSocketTask) async {
        while !Task.isCancelled {
            do {
                let message = try await task.receive()
                switch message {
                case .string(let text):
                    if let data = text.data(using: .utf8) {
                        await SekansRuntime.shared.handleIncomingMessageData(data)
                    }
                case .data(let data):
                    await SekansRuntime.shared.handleIncomingMessageData(data)
                @unknown default:
                    break
                }
            } catch {
                return
            }
        }
    }
}

#endif
