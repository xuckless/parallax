// The wire format of src/value.rs, byte for byte: little-endian, in order, no padding and no names. To add a type: a
// reader and a writer here, as value.rs says.

import Foundation

/// Reads values off a batch, in the order they were put. Borrows the bytes: valid only during the call it is given to.
/// Bytes that end early or hold no such value set `failed`; every value read from then on is empty.
public struct Reader {
  private var rest: UnsafeRawBufferPointer.SubSequence
  public private(set) var failed = false

  init(_ bytes: UnsafeRawPointer?, _ length: Int) {
    rest = UnsafeRawBufferPointer(start: bytes, count: length)[...]
  }

  var isEmpty: Bool { rest.isEmpty }

  private mutating func take(_ count: Int) -> UnsafeRawBufferPointer? {
    guard !failed, count <= rest.count else {
      failed = true
      return nil
    }
    defer { rest = rest.dropFirst(count) }
    return UnsafeRawBufferPointer(rebasing: rest.prefix(count))
  }

  private mutating func number<T: FixedWidthInteger>() -> T {
    take(MemoryLayout<T>.size).map { T(littleEndian: $0.loadUnaligned(as: T.self)) } ?? 0
  }

  public mutating func u8() -> UInt8 { number() }
  public mutating func u16() -> UInt16 { number() }
  public mutating func u32() -> UInt32 { number() }
  public mutating func u64() -> UInt64 { number() }
  public mutating func i32() -> Int32 { number() }
  public mutating func f64() -> Double { Double(bitPattern: number()) }
  public mutating func bool() -> Bool { u8() != 0 }

  public mutating func string() -> String {
    guard let bytes = take(Int(u32())) else { return "" }
    guard let text = String(bytes: bytes, encoding: .utf8) else {
      failed = true
      return ""
    }
    return text
  }

  public mutating func color() -> PlatformColor { PlatformColor(rgba: u32()) }

  public mutating func point() -> CGPoint {
    let (x, y) = (f64(), f64())
    return CGPoint(x: x, y: y)
  }

  public mutating func insets() -> PlatformInsets {
    let (top, right, bottom, left) = (f64(), f64(), f64(), f64())
    return PlatformInsets(top: top, left: left, bottom: bottom, right: right)
  }

  public mutating func option<T>(_ value: (inout Reader) -> T) -> T? { bool() ? value(&self) : nil }

  public mutating func array<T>(_ value: (inout Reader) -> T) -> [T] {
    var values: [T] = []
    for _ in 0..<u32() {
      values.append(value(&self))
      // A count from bytes that don't decode may be billions.
      if failed { return [] }
    }
    return values
  }
}

/// Puts values as `Reader` takes them.
public struct Writer {
  public private(set) var bytes: [UInt8] = []

  private mutating func number<T: FixedWidthInteger>(_ value: T) {
    withUnsafeBytes(of: value.littleEndian) { bytes.append(contentsOf: $0) }
  }

  public mutating func u8(_ value: UInt8) { number(value) }
  public mutating func u16(_ value: UInt16) { number(value) }
  public mutating func u32(_ value: UInt32) { number(value) }
  public mutating func u64(_ value: UInt64) { number(value) }
  public mutating func i32(_ value: Int32) { number(value) }
  public mutating func f64(_ value: Double) { number(value.bitPattern) }
  public mutating func bool(_ value: Bool) { u8(value ? 1 : 0) }

  public mutating func string(_ value: String) {
    let text = Array(value.utf8)
    u32(UInt32(text.count))
    bytes.append(contentsOf: text)
  }

  public mutating func color(_ value: PlatformColor) { u32(value.rgba) }

  public mutating func point(_ value: CGPoint) {
    f64(value.x)
    f64(value.y)
  }

  public mutating func insets(_ value: PlatformInsets) {
    for side in [value.top, value.right, value.bottom, value.left] { f64(side) }
  }

  public mutating func option<T>(_ value: T?, _ put: (inout Writer, T) -> Void) {
    bool(value != nil)
    if let value { put(&self, value) }
  }

  public mutating func array<T>(_ values: [T], _ put: (inout Writer, T) -> Void) {
    u32(UInt32(values.count))
    for value in values { put(&self, value) }
  }
}

/// An icon every target can draw (src/icon.rs): here, Apple's system symbol.
public struct Icon: Equatable {
  public var symbol: String
  /// What the other targets draw.
  public var path: String

  public init(symbol: String = "", path: String = "") {
    self.symbol = symbol
    self.path = path
  }

  public init(from reader: inout Reader) {
    self.init(symbol: reader.string(), path: reader.string())
  }

  public func put(into writer: inout Writer) {
    writer.string(symbol)
    writer.string(path)
  }
}
