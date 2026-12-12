import PDFKit
import parallax_inlay

/// Told after each layout: PDFKit can't go to a page before it has a size.
private final class LaidOutPdf: PDFView {
  var laidOut: () -> Void = {}
  #if canImport(UIKit)
  override func layoutSubviews() {
    super.layoutSubviews()
    laidOut()
  }
  #else
  override func layout() {
    super.layout()
    laidOut()
  }
  #endif
}

final class PdfViewInlay: PdfViewInlayBase {
  private let pdf = LaidOutPdf()
  /// `path` or `password` changed.
  private var isStale = false
  /// The page in view, once the document is at the app's page. Nil while that is still to come.
  private var shown: Int?
  private var pageObserver: NSObjectProtocol?

  override var view: PlatformView { pdf }

  override init() {
    super.init()
    pdf.autoScales = true
    pdf.delegate = self
    pdf.laidOut = { [weak self] in if self?.shown == nil { self?.turn() } }
    pageObserver = NotificationCenter.default.addObserver(forName: .PDFViewPageChanged, object: pdf, queue: .main) {
      [weak self] _ in MainActor.assumeIsolated { self?.pageChanged() }
    }
  }

  override func setPath(_ path: String) { isStale = true }
  override func setPassword(_ password: String?) { isStale = true }
  override func setPage(_ page: Int) { if !isStale { turn() } }

  override func done() {
    guard isStale else { return }
    isStale = false
    shown = nil
    pdf.document = nil
    guard !props.path.isEmpty else { return }
    guard let document = PDFDocument(url: URL(fileURLWithPath: props.path)) else {
      return emitFailed("there is no PDF at \(props.path)")
    }
    guard !document.isLocked || document.unlock(withPassword: props.password ?? "") else {
      return emitFailed("the PDF wants \(props.password == nil ? "a" : "another") password")
    }
    pdf.document = document
    turn()
    emitOpened(document.pageCount)
    drawn()
  }

  /// To the app's page.
  private func turn() {
    guard pdf.bounds.width > 0, let document = pdf.document, document.pageCount > 0 else { return }
    guard let page = document.page(at: min(max(props.page, 0), document.pageCount - 1)) else { return }
    // Until it is there, a page PDFKit passes is not the person's.
    shown = nil
    pdf.go(to: page)
    shown = current
  }

  private var current: Int? { pdf.currentPage.flatMap { pdf.document?.index(for: $0) } }

  private func pageChanged() {
    // Near the end the app's page may not reach the top, and another one counts as the current: not the person's doing.
    guard shown != nil, let current, current != shown else { return }
    shown = current
    if current != props.page { emitPage(current) }
  }

  override func disconnect() {
    super.disconnect()
    if let pageObserver { NotificationCenter.default.removeObserver(pageObserver) }
    pdf.laidOut = {}
    pdf.delegate = nil
    pdf.document = nil
  }
}

extension PdfViewInlay: PDFViewDelegate {
  /// PDFKit opens nothing itself once this is here.
  func pdfViewWillClick(onLink sender: PDFView, with url: URL) { emitLink(url.absoluteString) }
}
