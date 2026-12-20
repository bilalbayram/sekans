#if canImport(SwiftUI)
import SwiftUI

public extension View {
    /// Registers this SwiftUI view's source location and props with Sekans Studio and binds
    /// a matching `accessibilityIdentifier` so AXe Grab resolves directly to `file:line`.
    /// Updates automatically whenever `props` changes.
    func sekansSource(
        id: String? = nil,
        name: String? = nil,
        props: [String: String] = [:],
        file: StaticString = #fileID,
        line: UInt = #line
    ) -> some View {
        #if DEBUG
        let fileStr = "\(file)"
        let inferredName = name ?? SekansSwiftUIHelpers.inferViewName(from: fileStr)
        let resolvedID = id ?? "sekans.\(inferredName).L\(line)"
        return self
            .accessibilityIdentifier(resolvedID)
            .task(id: props) {
                Sekans.registerSource(
                    id: resolvedID,
                    viewName: inferredName,
                    file: fileStr,
                    line: line,
                    props: props
                )
            }
        #else
        return self
        #endif
    }

    /// Reports the active screen path to Sekans Studio when this view appears.
    func sekansScreen(_ path: String, id: String? = nil) -> some View {
        #if DEBUG
        return self.onAppear {
            Sekans.reportRoute(path, screenID: id)
        }
        #else
        return self
        #endif
    }
}

enum SekansSwiftUIHelpers {
    static func inferViewName(from fileID: String) -> String {
        let filename = fileID.split(separator: "/").last.map(String.init) ?? fileID
        if filename.hasSuffix(".swift") {
            return String(filename.dropLast(6))
        }
        return filename
    }
}
#endif
