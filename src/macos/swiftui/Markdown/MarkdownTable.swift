import AppKit
import SwiftUI

struct MarkdownTable: View {
    let runs: [MarkdownRun]
    private var rows: [Int] { Array(Set(runs.compactMap { $0.table?.row })).sorted() }
    private var columns: Int { runs.first?.table?.columns ?? 1 }
    private func cell(_ row: Int, _ col: Int) -> [MarkdownRun] {
        runs.filter { $0.table?.row == row && $0.table?.column == col }
    }

    private func widths(_ viewport: CGFloat) -> [CGFloat] {
        let natural = (0..<columns).map { col in
            min(
                400,
                max(
                    65,
                    CGFloat(rows.map { cell($0, col).map(\.text).joined().count }.max() ?? 0) * 6.8
                        * messageFontSize / 13
                        + 16))
        }
        let sum = natural.reduce(0, +)
        let total = min(max(viewport, sum), viewport * 2)
        return natural.map { max(1, $0 / sum * total) }
    }
    var body: some View {
        GeometryReader { geometry in
            let widths = widths(geometry.size.width)
            ScrollView(.horizontal) {
                VStack(spacing: 0) {
                    ForEach(rows, id: \.self) { row in
                        HStack(alignment: .top, spacing: 0) {
                            ForEach(0..<columns, id: \.self) { col in
                                let values = cell(row, col)
                                let alignment: Alignment =
                                    values.first?.table?.alignment == "right"
                                    ? .topTrailing
                                    : values.first?.table?.alignment == "center"
                                        ? .top : .topLeading
                                Text(richText(values, trim: true)).textSelection(.enabled)
                                    .frame(width: max(1, widths[col] - 16), alignment: alignment)
                                    .padding(8)
                                    .frame(maxHeight: .infinity, alignment: alignment)
                                    .background(row == 0 ? Color.white.opacity(0.05) : .clear)
                                    .border(dim.opacity(0.3), width: 0.5)
                            }
                        }.fixedSize(horizontal: false, vertical: true)
                    }
                }.frame(width: widths.reduce(0, +))
                    .background(
                        GeometryReader { g in
                            Color.clear.preference(key: TableHeight.self, value: g.size.height)
                        })
            }.onPreferenceChange(TableHeight.self) { height = max(24, $0) }
        }.frame(height: height + 12)
    }
    @State private var height: CGFloat = 48
}

struct TableHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}
