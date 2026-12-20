import Foundation
#if canImport(os)
import os
#endif

#if DEBUG

public final class SekansURLProtocol: URLProtocol, @unchecked Sendable {
    static let handledKey = "com.sekans.SekansURLProtocol.handled"
    static let maxErrorBodyBytes = 512

    private struct ConfigState: Sendable {
        var studioHost: String = "127.0.0.1"
        var studioPort: Int = 7777
        var isInstalled: Bool = false
        var captureResponseBody: Bool = false
    }

    private struct TaskState: Sendable {
        var task: URLSessionDataTask?
        var isStopped: Bool = false
    }

    private static let configLock = OSAllocatedUnfairLock(initialState: ConfigState())
    private static let forwardSession: URLSession = {
        let cfg = URLSessionConfiguration.default
        cfg.protocolClasses = (cfg.protocolClasses ?? []).filter { $0 != SekansURLProtocol.self }
        return URLSession(configuration: cfg)
    }()

    private let taskLock = OSAllocatedUnfairLock(initialState: TaskState())

    public static func install(studioURL: URL, captureResponseBody: Bool = false) {
        let host = studioURL.host?.lowercased() ?? "127.0.0.1"
        let port = effectivePort(for: studioURL)
        configLock.withLock { state in
            state.studioHost = host
            state.studioPort = port
            state.captureResponseBody = captureResponseBody
            if !state.isInstalled {
                URLProtocol.registerClass(SekansURLProtocol.self)
                state.isInstalled = true
            }
        }
    }

    public static func uninstall() {
        configLock.withLock { state in
            if state.isInstalled {
                URLProtocol.unregisterClass(SekansURLProtocol.self)
                state.isInstalled = false
            }
        }
    }

    static func effectivePort(for url: URL) -> Int {
        if let explicit = url.port {
            return explicit
        }
        return url.scheme?.lowercased() == "https" ? 443 : 80
    }

    /// Returns true if a URL should bypass interception (e.g. non-HTTP(S) or pointing at Sekans Studio).
    public static func shouldBypass(url: URL, studioHost: String, studioPort: Int?) -> Bool {
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else {
            return true
        }
        guard let host = url.host?.lowercased() else {
            return true
        }
        let normalizedStudioHost = studioHost.lowercased()
        let targetIsLoopback = host == "127.0.0.1" || host == "localhost" || host == "::1"
        let studioIsLoopback = normalizedStudioHost == "127.0.0.1" || normalizedStudioHost == "localhost" || normalizedStudioHost == "::1"
        let hostMatches = (host == normalizedStudioHost) || (targetIsLoopback && studioIsLoopback)

        let targetPort = effectivePort(for: url)
        let normalizedStudioPort = studioPort ?? (scheme == "https" ? 443 : 80)
        if hostMatches && targetPort == normalizedStudioPort {
            return true
        }
        return false
    }

    /// Truncates an error response body to at most `maxBytes` UTF-8 bytes and reports whether truncation occurred.
    public static func sanitizedErrorBody(from data: Data?, maxBytes: Int = 512) -> String? {
        sanitizedErrorBodyWithTruncation(from: data, maxBytes: maxBytes).body
    }

    public static func sanitizedErrorBodyWithTruncation(
        from data: Data?,
        maxBytes: Int = 512
    ) -> (body: String?, truncated: Bool) {
        guard let data, !data.isEmpty else { return (nil, false) }
        let truncated = data.count > maxBytes
        let slice = data.prefix(maxBytes)
        let text = String(decoding: slice, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
        return (text.isEmpty ? nil : text, truncated)
    }

    /// Strips credentials, query parameters, and fragments; never inspects Authorization/Cookie headers.
    public static func sanitizedURLString(from url: URL) -> String {
        guard var comps = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return url.absoluteString.split(whereSeparator: { $0 == "?" || $0 == "#" }).first.map(String.init) ?? ""
        }
        comps.user = nil
        comps.password = nil
        comps.query = nil
        comps.fragment = nil
        return comps.url?.absoluteString ?? ""
    }

    public override class func canInit(with request: URLRequest) -> Bool {
        if URLProtocol.property(forKey: handledKey, in: request) != nil {
            return false
        }
        guard let url = request.url else {
            return false
        }
        let (studioHost, studioPort) = configLock.withLock { ($0.studioHost, $0.studioPort) }
        return !shouldBypass(url: url, studioHost: studioHost, studioPort: studioPort)
    }

    public override class func canonicalRequest(for request: URLRequest) -> URLRequest {
        request
    }

    public override func startLoading() {
        let alreadyStopped = taskLock.withLock { state -> Bool in
            state.isStopped
        }
        if alreadyStopped {
            return
        }

        let mutableReq = (request as NSURLRequest).mutableCopy() as! NSMutableURLRequest
        URLProtocol.setProperty(true, forKey: Self.handledKey, in: mutableReq)
        let forwardedRequest = mutableReq as URLRequest
        let method = forwardedRequest.httpMethod ?? "GET"
        let urlString = forwardedRequest.url.map(Self.sanitizedURLString(from:)) ?? ""
        let startTime = Date()

        let dataTask = Self.forwardSession.dataTask(with: forwardedRequest) { [weak self] data, response, error in
            guard let self else { return }

            let wasStopped = self.taskLock.withLock { state -> Bool in
                state.task = nil
                return state.isStopped
            }
            // Per URLProtocol contract, never call self.client or report spurious cancellation errors after stopLoading().
            if wasStopped {
                return
            }

            let durationMs = UInt64(max(0, Date().timeIntervalSince(startTime) * 1000.0))

            if let error {
                let rawDesc = error.localizedDescription
                let descTruncated = rawDesc.count > Self.maxErrorBodyBytes
                SekansRuntime.shared.reportNetwork(
                    SekansNetworkEvent(
                        method: method,
                        url: urlString,
                        status: 0,
                        ok: false,
                        durationMs: durationMs,
                        errorBody: String(rawDesc.prefix(Self.maxErrorBodyBytes)),
                        errorBodyTruncated: descTruncated
                    )
                )
                self.client?.urlProtocol(self, didFailWithError: error)
                return
            }

            if let response {
                let status = (response as? HTTPURLResponse)?.statusCode ?? 200
                let ok = (200..<400).contains(status)
                let shouldCaptureBody = Self.configLock.withLock { $0.captureResponseBody }
                let (errBody, errTruncated): (String?, Bool) = (ok || !shouldCaptureBody)
                    ? (nil, false)
                    : Self.sanitizedErrorBodyWithTruncation(from: data, maxBytes: Self.maxErrorBodyBytes)
                SekansRuntime.shared.reportNetwork(
                    SekansNetworkEvent(
                        method: method,
                        url: urlString,
                        status: status,
                        ok: ok,
                        durationMs: durationMs,
                        errorBody: errBody,
                        errorBodyTruncated: errTruncated
                    )
                )
                self.client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            }

            if let data, !data.isEmpty {
                self.client?.urlProtocol(self, didLoad: data)
            }
            self.client?.urlProtocolDidFinishLoading(self)
        }

        let shouldStart = taskLock.withLock { state -> Bool in
            if state.isStopped {
                return false
            }
            state.task = dataTask
            return true
        }
        if shouldStart {
            dataTask.resume()
        } else {
            dataTask.cancel()
        }
    }

    public override func stopLoading() {
        let activeTask = taskLock.withLock { state -> URLSessionDataTask? in
            state.isStopped = true
            let current = state.task
            state.task = nil
            return current
        }
        activeTask?.cancel()
    }
}

#else

public enum SekansURLProtocol {
    public static func install(studioURL: URL, captureResponseBody: Bool = false) {}
    public static func uninstall() {}
}

#endif
