import AppKit
import SwiftUI

// A nil output buffer queries the required JSON byte count. Inputs are borrowed
// only for this synchronous call; the second pass supplies a writable buffer.
public typealias ParseMarkdown =
    @convention(c) (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int

// Resolves an opaque session/image identifier to a retained native image resource.
public typealias LoadImage =
    @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) ->
    UnsafeMutableRawPointer?

// Queues a copied command. Acceptance does not imply agent-side delivery.
public typealias EmitCommand =
    @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Bool
@MainActor enum MarkdownBridge { static var parse: ParseMarkdown? }
