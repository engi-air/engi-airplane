import AppKit
import SwiftUI

struct MessageView: View, Equatable {
    let markdown: String
    @StateObject private var model: MarkdownModel
    init(markdown: String) {
        self.markdown = markdown
        _model = StateObject(wrappedValue: MarkdownModel(markdown))
    }
    nonisolated static func == (a: Self, b: Self) -> Bool { a.markdown == b.markdown }
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if model.blocks.isEmpty && !markdown.isEmpty {
                Text(markdown).font(.system(size: messageFontSize)).foregroundStyle(dim)
                    .textSelection(.enabled)
            }
            ForEach(model.blocks) { block in
                Group {
                    if block.table {
                        MarkdownTable(runs: block.runs)
                    } else if block.code {
                        VStack(alignment: .leading, spacing: 4) {
                            if let language = block.runs.first?.codeLanguage {
                                Text(language).font(.system(size: 10)).foregroundStyle(
                                    dim.opacity(0.7)
                                )
                                .padding(.horizontal, 10).padding(.top, 8)
                            }
                            ScrollView(.horizontal) {
                                Text(richText(block.runs, trim: true)).textSelection(.enabled)
                                    .lineLimit(nil)
                                    .fixedSize(
                                        horizontal: true, vertical: true
                                    ).padding(.horizontal, 10)
                                    .padding(.top, block.runs.first?.codeLanguage == nil ? 10 : 0)
                                    .padding(.bottom, 10)
                            }
                        }.background(CommandSurface())
                    } else if let marker = block.marker {
                        HStack(alignment: .firstTextBaseline, spacing: 0) {
                            Text(marker).font(.system(size: messageFontSize)).foregroundStyle(dim)
                                .fixedSize().frame(
                                    width: block.markerWidth, alignment: .leading)
                            Text(richText(Array(block.runs.dropFirst()), trim: true)).textSelection(
                                .enabled
                            ).fixedSize(horizontal: false, vertical: true).frame(
                                maxWidth: .infinity, alignment: .leading)
                        }
                    } else {
                        Text(richText(block.runs, trim: true)).textSelection(.enabled).fixedSize(
                            horizontal: false, vertical: true
                        ).frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.leading, block.runs.first?.quote == true ? 10 : 0)
                            .overlay(alignment: .leading) {
                                if block.runs.first?.quote == true {
                                    Rectangle().fill(dim.opacity(0.35)).frame(width: 2)
                                }
                            }
                    }
                }.padding(
                    .leading, block.contentInset - (block.marker == nil ? 0 : block.markerWidth))
            }
        }.onChange(of: markdown) { model.load($0) }
    }
}
