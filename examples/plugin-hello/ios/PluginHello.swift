// plugin-hello's iOS side, compiled and linked into the app by cargo-parallax ([package.metadata.parallax.ios]).
import Foundation

/// Called from Rust (src/ios.rs): a greeting with the value the plugin put in the app's Info.plist. Returns a C
/// string from strdup, which Rust frees.
@_cdecl("plugin_hello_greeting")
public func plugin_helloGreeting() -> UnsafeMutablePointer<CChar>? {
    let from = Bundle.main.object(forInfoDictionaryKey: "PluginHelloGreeting") as? String ?? "no Info.plist key"
    let version = ProcessInfo.processInfo.operatingSystemVersion
    return strdup("Hello from Swift on iOS \(version.majorVersion).\(version.minorVersion), \(from)")
}
