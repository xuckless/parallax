// Ported from expo/expo packages/expo-video/ios/ContentKeyDelegate.swift and ContentKeyManager.swift @
// 02524120d4116268ccdc11a55ebe8ca1ca7c4476. Copyright 2024-present 650 Industries. MIT, see third_party/expo/LICENSE.

import AVFoundation

/// FairPlay's keys for one asset, fetched from the app's licence server. It runs on a queue of its own, where it waits
/// for the network.
final class ContentKeys: NSObject, AVContentKeySessionDelegate {
  private struct Failure: LocalizedError {
    let errorDescription: String?
  }

  private let drm: DrmConfiguration
  private let session = AVContentKeySession(keySystem: .fairPlayStreaming)

  init(_ drm: DrmConfiguration, for asset: AVURLAsset) {
    self.drm = drm
    super.init()
    session.setDelegate(self, queue: DispatchQueue(label: "parallax.inlay.content-keys"))
    session.addContentKeyRecipient(asset)
  }

  func contentKeySession(_ session: AVContentKeySession, didProvide keyRequest: AVContentKeyRequest) {
    provideKey(keyRequest)
  }

  func contentKeySession(
    _ session: AVContentKeySession, didProvideRenewingContentKeyRequest keyRequest: AVContentKeyRequest
  ) {
    provideKey(keyRequest)
  }

  func contentKeySession(
    _ session: AVContentKeySession, shouldRetry keyRequest: AVContentKeyRequest,
    reason retryReason: AVContentKeyRequest.RetryReason
  ) -> Bool {
    [.timedOut, .receivedResponseWithExpiredLease, .receivedObsoleteContentKey].contains(retryReason)
  }

  private func provideKey(_ keyRequest: AVContentKeyRequest) {
    do {
      guard let url = keyRequest.identifier as? String else {
        throw Failure(errorDescription: "the stream names no key")
      }
      let contentId = Data(url.replacingOccurrences(of: "skd://", with: "").utf8)
      let certificate = try Self.fetch(Self.request(drm.fairplayCertificateUrl), "the FairPlay certificate")
      guard SecCertificateCreateWithData(nil, certificate as CFData) != nil else {
        throw Failure(errorDescription: "the FairPlay certificate received from the server is invalid")
      }
      keyRequest.makeStreamingContentKeyRequestData(
        forApp: certificate, contentIdentifier: contentId, options: [AVContentKeyRequestProtocolVersionsKey: [1]]
      ) { [drm] spc, error in
        do {
          guard let spc else { throw error ?? Failure(errorDescription: "no key request was made") }
          var license = try Self.request(drm.licenseUrl)
          license.httpMethod = "POST"
          license.httpBody = spc
          for header in drm.licenseRequestHeaders { license.setValue(header.value, forHTTPHeaderField: header.name) }
          let ckc = try Self.fetch(license, "the FairPlay key")
          keyRequest.processContentKeyResponse(AVContentKeyResponse(fairPlayStreamingKeyResponseData: ckc))
        } catch {
          // The item fails with this error, and the player says so.
          keyRequest.processContentKeyResponseError(error)
        }
      }
    } catch {
      keyRequest.processContentKeyResponseError(error)
    }
  }

  private static func request(_ url: String) throws -> URLRequest {
    guard let url = URL(string: url) else { throw Failure(errorDescription: "not a URL: \(url)") }
    return URLRequest(url: url)
  }

  private static func fetch(_ request: URLRequest, _ what: String) throws -> Data {
    var answer: (data: Data?, response: URLResponse?, error: Error?)
    let semaphore = DispatchSemaphore(value: 0)
    URLSession.shared.dataTask(with: request) {
      answer = ($0, $1, $2)
      semaphore.signal()
    }.resume()
    semaphore.wait()
    if let error = answer.error {
      throw Failure(errorDescription: "\(what) did not load: \(error.localizedDescription)")
    }
    if let code = (answer.response as? HTTPURLResponse)?.statusCode, code != 200 {
      throw Failure(errorDescription: "\(what) did not load: status \(code)")
    }
    guard let data = answer.data, !data.isEmpty else { throw Failure(errorDescription: "\(what) is empty") }
    return data
  }
}
