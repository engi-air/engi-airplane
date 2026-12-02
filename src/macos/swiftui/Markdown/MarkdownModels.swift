import AppKit
import SwiftUI

struct MarkdownCell: Decodable {
    let id: Int
    let row: Int
    let column: Int
    let columns: Int
    let header: Bool
    let alignment: String
}

struct MarkdownRun: Decodable {
    let text: String
    let bold: Bool
    let italic: Bool
    let code: Bool
    let blockCode: String?
    let codeLanguage: String?
    let codeBlockId: Int?
    let syntax: SyntaxColors?
    let strike: Bool
    let heading: Int
    let depth: Int
    let quote: Bool
    let link: String?
    let table: MarkdownCell?
    let cellEnd: Bool
}

struct MarkdownBlock: Identifiable {
    let id: Int
    let runs: [MarkdownRun]
    let table: Bool
    let code: Bool
    let contentInset: CGFloat
    let markerWidth: CGFloat
    var marker: String? {
        guard !table, !code, let run = runs.first, run.depth > 0,
            (run.text == "• "
                || run.text.range(of: "^[0-9]+\\. $", options: .regularExpression) != nil)
        else { return nil }
        return run.text
    }
}

@MainActor final class MarkdownModel: ObservableObject {
    @Published var blocks: [MarkdownBlock] = []
    var source = ""
    init(_ source: String) { load(source) }
    func load(_ value: String) {
        guard value != source else { return }
        source = value
        let bytes = Array(value.utf8)
        guard let parse = MarkdownBridge.parse else { return }
        let count = bytes.withUnsafeBufferPointer { parse($0.baseAddress, $0.count, nil, 0) }
        guard count > 0, count <= 32 * 1024 * 1024 else {
            blocks = []
            return
        }
        var result = [UInt8](repeating: 0, count: count)
        let copied = bytes.withUnsafeBufferPointer { input in
            result.withUnsafeMutableBufferPointer {
                parse(input.baseAddress, input.count, $0.baseAddress, $0.count)
            }
        }
        guard copied == count,
            let runs = try? JSONDecoder().decode([MarkdownRun].self, from: Data(result))
        else {
            blocks = []
            return
        }
        var groups: [[MarkdownRun]] = []
        for run in runs {
            let marker =
                run.depth > 0 && run.blockCode == nil && run.table == nil
                && (run.text == "• "
                    || run.text.range(of: "^[0-9]+\\. $", options: .regularExpression) != nil)
            if let last = groups.last?.last, !marker, last.table?.id == run.table?.id,
                last.codeBlockId == run.codeBlockId,
                (last.blockCode != nil) == (run.blockCode != nil), last.depth == run.depth,
                last.quote == run.quote
            {
                groups[groups.count - 1].append(run)
            } else {
                groups.append([run])
            }
        }
        var markerWidths: [CGFloat] = []
        blocks = groups.filter {
            $0.contains {
                !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || $0.table != nil
            }
        }.enumerated().map {
            let runs = $0.element
            let depth = runs.first?.depth ?? 0
            let marker = runs.first.flatMap { run -> String? in
                guard run.blockCode == nil, run.table == nil, depth > 0,
                    run.text == "• "
                        || run.text.range(of: "^[0-9]+\\. $", options: .regularExpression) != nil
                else { return nil }
                return run.text
            }
            if depth == 0 { markerWidths.removeAll() }
            while markerWidths.count < depth { markerWidths.append(14) }
            if let marker {
                markerWidths[depth - 1] = max(
                    14,
                    (marker as NSString).size(withAttributes: [
                        .font: NSFont.systemFont(ofSize: messageFontSize)
                    ]).width)
            }
            let width = depth > 0 ? markerWidths[depth - 1] : 0
            let inset = CGFloat(depth) * 12 + markerWidths.prefix(depth).reduce(0, +)
            return MarkdownBlock(
                id: $0.offset, runs: $0.element, table: $0.element.first?.table != nil,
                code: $0.element.first?.blockCode != nil, contentInset: inset, markerWidth: width)
        }
    }
}
