import AppKit
import SwiftUI

let messageFontSize: CGFloat = 14

func richText(_ runs: [MarkdownRun], trim: Bool = false) -> AttributedString {
    var result = AttributedString()
    for run in runs where !run.cellEnd {
        var value = AttributedString(run.text)
        let size: CGFloat =
            run.heading == 1
            ? messageFontSize + 3
            : run.heading == 2
                ? messageFontSize + 2
                : run.heading == 3 ? messageFontSize + 1 : run.code ? 12 : messageFontSize
        var font = run.code ? Font.system(size: size, design: .monospaced) : Font.system(size: size)
        if run.bold { font = font.bold() }
        if run.italic { font = font.italic() }
        value.font = font
        value.foregroundColor = run.syntax?.color ?? (run.heading > 0 ? ink : dim)
        if run.strike { value.strikethroughStyle = .single }
        if run.code && run.blockCode == nil { value.backgroundColor = Color.purple.opacity(0.12) }
        if let link = run.link, let url = URL(string: link),
            ["https", "http", "mailto"].contains(url.scheme ?? "")
        {
            value.link = url
            value.foregroundColor = keyFocus
        }
        result.append(value)
    }
    if trim {
        while result.characters.first == "\n" {
            result.removeSubrange(
                result.startIndex..<result.index(afterCharacter: result.startIndex))
        }
        while result.characters.last == "\n" {
            result.removeSubrange(result.index(beforeCharacter: result.endIndex)..<result.endIndex)
        }
    }
    return result
}

struct SyntaxColors: Decodable {
    let light: [UInt8]
    let dark: [UInt8]
    var color: Color {
        Color(
            nsColor: NSColor(
                name: nil,
                dynamicProvider: { appearance in
                    let channels =
                        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light
                    guard channels.count == 3 else { return .textColor }
                    return NSColor(
                        srgbRed: Double(channels[0]) / 255, green: Double(channels[1]) / 255,
                        blue: Double(channels[2]) / 255, alpha: 1)
                }))
    }
}
