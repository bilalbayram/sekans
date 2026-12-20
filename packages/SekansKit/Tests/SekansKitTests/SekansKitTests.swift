import Foundation
import Testing
@testable import SekansKit

@Suite(.serialized)
struct SekansKitTests {
    @Test
    func bridgeWebSocketURLNormalization() throws {
        let httpURL = try #require(URL(string: "http://127.0.0.1:7777"))
        #expect(
            Sekans.makeBridgeWebSocketURL(from: httpURL)?.absoluteString
                == "ws://127.0.0.1:7777/api/ios/bridge"
        )

        let httpsURL = try #require(URL(string: "https://studio.local:8443/"))
        #expect(
            Sekans.makeBridgeWebSocketURL(from: httpsURL)?.absoluteString
                == "wss://studio.local:8443/api/ios/bridge"
        )

        let explicitWS = try #require(URL(string: "ws://127.0.0.1:7777/api/ios/bridge"))
        #expect(
            Sekans.makeBridgeWebSocketURL(from: explicitWS)?.absoluteString
                == "ws://127.0.0.1:7777/api/ios/bridge"
        )
    }

    @Test
    func wireJSONEncodingAndIncomingCommandDecoding() throws {
        let entry = SekansSourceEntry(
            viewName: "PayButton",
            file: "DemoApp/Checkout/PayButton.swift",
            line: 48,
            props: ["variant": "primary"]
        )
        let data = try JSONEncoder().encode(SekansSourceMapPayload(entries: ["pay.btn": entry]))
        let obj = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(obj["type"] as? String == "source_map")
        let entries = try #require(obj["entries"] as? [String: [String: Any]])
        #expect(entries["pay.btn"]?["view_name"] as? String == "PayButton")
        #expect(entries["pay.btn"]?["file"] as? String == "DemoApp/Checkout/PayButton.swift")
        #expect(entries["pay.btn"]?["line"] as? Int == 48)

        let netEvent = SekansNetworkEvent(
            method: "POST",
            url: "https://api.example.com/orders",
            status: 500,
            ok: false,
            durationMs: 124,
            errorBody: "Internal Error",
            errorBodyTruncated: true
        )
        let netData = try JSONEncoder().encode(netEvent)
        let netObj = try #require(try JSONSerialization.jsonObject(with: netData) as? [String: Any])
        #expect(netObj["type"] as? String == "network")
        #expect(netObj["duration_ms"] as? Int == 124)
        #expect(netObj["error_body"] as? String == "Internal Error")
        #expect(netObj["error_body_truncated"] as? Bool == true)

        let navData = Data(#"{"type":"navigate","screen_id":"checkout","path":"/checkout"}"#.utf8)
        #expect(
            Sekans.decodeIncomingCommand(from: navData)
                == .navigate(screenID: "checkout", path: "/checkout")
        )

        let reloadData = Data(#"{"type":"reload"}"#.utf8)
        #expect(Sekans.decodeIncomingCommand(from: reloadData) == .reload)

        let pongData = Data(#"{"type":"pong"}"#.utf8)
        #expect(Sekans.decodeIncomingCommand(from: pongData) == .pong)
    }

    @Test
    func sourceRegistrationAnd2000EntryCap() {
        Sekans.resetForTesting()
        for i in 0..<2010 {
            Sekans.registerSource(
                id: "node.\(i)",
                viewName: "RowView",
                file: "List/RowView.swift",
                line: UInt(i + 1),
                props: ["idx": "\(i)"]
            )
        }
        let snapshot = Sekans.registeredSources()
        #expect(snapshot.count == 2000)
        #expect(snapshot["node.0"]?.viewName == "RowView")
        #expect(snapshot["node.2005"] == nil)

        // Updating an existing entry still succeeds when at capacity
        Sekans.registerSource(
            id: "node.0",
            viewName: "RowView",
            file: "List/RowView.swift",
            line: 1,
            props: ["idx": "updated"]
        )
        #expect(Sekans.registeredSources()["node.0"]?.props["idx"] == "updated")
        Sekans.resetForTesting()
    }

    @Test
    func urlProtocolBypassesStudioHostNormalizesDefaultPortsAndRedactsSecrets() throws {
        let studioURL = try #require(URL(string: "http://127.0.0.1:7777/api/ios/bridge"))
        let localhostStudio = try #require(URL(string: "http://localhost:7777/api/bootstrap"))
        let defaultHTTPStudio = try #require(URL(string: "http://localhost:80/api/bootstrap"))
        let implicitHTTPStudio = try #require(URL(string: "http://127.0.0.1/api/bootstrap"))
        let explicitHTTPSStudio = try #require(URL(string: "https://studio.local:443/api/bootstrap"))
        let apiURL = try #require(URL(string: "https://api.acme.dev/v1/orders"))
        let otherLocalPort = try #require(URL(string: "http://127.0.0.1:8080/graphql"))
        let fileURL = try #require(URL(string: "file:///tmp/test.json"))

        #expect(SekansURLProtocol.shouldBypass(url: studioURL, studioHost: "127.0.0.1", studioPort: 7777))
        #expect(SekansURLProtocol.shouldBypass(url: localhostStudio, studioHost: "127.0.0.1", studioPort: 7777))
        #expect(SekansURLProtocol.shouldBypass(url: defaultHTTPStudio, studioHost: "127.0.0.1", studioPort: nil))
        #expect(SekansURLProtocol.shouldBypass(url: implicitHTTPStudio, studioHost: "localhost", studioPort: 80))
        #expect(SekansURLProtocol.shouldBypass(url: explicitHTTPSStudio, studioHost: "studio.local", studioPort: nil))
        #expect(SekansURLProtocol.shouldBypass(url: explicitHTTPSStudio, studioHost: "STUDIO.LOCAL", studioPort: nil))
        #expect(SekansURLProtocol.shouldBypass(url: localhostStudio, studioHost: "LOCALHOST", studioPort: 7777))
        #expect(!SekansURLProtocol.shouldBypass(url: apiURL, studioHost: "127.0.0.1", studioPort: 7777))
        #expect(!SekansURLProtocol.shouldBypass(url: otherLocalPort, studioHost: "127.0.0.1", studioPort: 7777))
        #expect(SekansURLProtocol.shouldBypass(url: fileURL, studioHost: "127.0.0.1", studioPort: 7777))

        // Handled marker prevents infinite recursion
        let req = NSMutableURLRequest(url: apiURL)
        URLProtocol.setProperty(true, forKey: SekansURLProtocol.handledKey, in: req)
        #expect(!SekansURLProtocol.canInit(with: req as URLRequest))

        // Error body truncation <= 512 bytes & truncation metadata
        let shortRes = SekansURLProtocol.sanitizedErrorBodyWithTruncation(from: Data("  short body \n".utf8), maxBytes: 512)
        #expect(shortRes.body == "short body")
        #expect(shortRes.truncated == false)

        let exactBody = Data(repeating: UInt8(ascii: "e"), count: 512)
        let exactRes = SekansURLProtocol.sanitizedErrorBodyWithTruncation(from: exactBody, maxBytes: 512)
        #expect(exactRes.body?.utf8.count == 512)
        #expect(exactRes.truncated == false)

        let longBody = Data(repeating: UInt8(ascii: "x"), count: 1024)
        let longRes = SekansURLProtocol.sanitizedErrorBodyWithTruncation(from: longBody, maxBytes: 512)
        #expect(longRes.body?.utf8.count == 512)
        #expect(longRes.truncated == true)

        let wsRes = SekansURLProtocol.sanitizedErrorBodyWithTruncation(from: Data("   \n\t ".utf8), maxBytes: 512)
        #expect(wsRes.body == nil)
        #expect(wsRes.truncated == false)

        let truncated = try #require(SekansURLProtocol.sanitizedErrorBody(from: longBody, maxBytes: 512))
        #expect(truncated.utf8.count == 512)

        // Credentials, query parameters, and fragments are stripped completely
        let authURL = try #require(
            URL(string: "https://user:secret@api.acme.dev/items?page=2&token=abc123&api_key=xyz#section")
        )
        let sanitized = SekansURLProtocol.sanitizedURLString(from: authURL)
        #expect(sanitized == "https://api.acme.dev/items")
    }

    @Test
    func configureSessionPrependsProtocolIdempotently() {
        let cfg = URLSessionConfiguration.ephemeral
        Sekans.configureSession(cfg)
        Sekans.configureSession(cfg)
        let classes = cfg.protocolClasses ?? []
        let matches = classes.filter { $0 == SekansURLProtocol.self }
        #expect(matches.count == 1)
        #expect(classes.first == SekansURLProtocol.self)
    }

    @Test
    func urlProtocolStopLoadingSuppressesClientCallbacks() async throws {
        final class RecordingClient: NSObject, URLProtocolClient, @unchecked Sendable {
            var callbackCount = 0
            func urlProtocol(_ protocol: URLProtocol, wasRedirectedTo request: URLRequest, redirectResponse: URLResponse) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, cachedResponseIsValid cachedResponse: CachedURLResponse) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, didReceive response: URLResponse, cacheStoragePolicy policy: URLCache.StoragePolicy) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, didLoad data: Data) { callbackCount += 1 }
            func urlProtocolDidFinishLoading(_ protocol: URLProtocol) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, didFailWithError error: Error) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, didReceive challenge: URLAuthenticationChallenge) { callbackCount += 1 }
            func urlProtocol(_ protocol: URLProtocol, didCancel challenge: URLAuthenticationChallenge) { callbackCount += 1 }
        }

        let client = RecordingClient()
        let url = try #require(URL(string: "http://127.0.0.1:1/unreachable"))
        let proto = SekansURLProtocol(request: URLRequest(url: url), cachedResponse: nil, client: client)
        proto.startLoading()
        proto.stopLoading()
        try await Task.sleep(nanoseconds: 150_000_000)
        #expect(client.callbackCount == 0)
    }

    @Test
    func navigationCommandDispatchesOnMainActorAndDeduplicatesByID() async {
        Sekans.resetForTesting()

        final class Box: @unchecked Sendable {
            var calls: [String] = []
        }
        let received = Box()

        // Registering twice with the same default ID replaces the handler (prevents SwiftUI .onAppear leaks)
        Sekans.onNavigate { path in
            received.calls.append("old:\(path)")
        }
        Sekans.onNavigate { path in
            received.calls.append("new:\(path)")
        }

        let cmd = Data(#"{"type":"navigate","screen_id":"orders","path":"/orders/42"}"#.utf8)
        await Sekans.handleIncomingMessageData(cmd)
        #expect(received.calls == ["new:/orders/42"])

        Sekans.removeNavigateHandler()
        await Sekans.handleIncomingMessageData(cmd)
        #expect(received.calls == ["new:/orders/42"])

        Sekans.resetForTesting()
    }
}
