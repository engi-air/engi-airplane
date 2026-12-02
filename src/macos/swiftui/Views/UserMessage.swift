import SwiftUI

struct UserMessage: View {
    let text: String
    let media: [MediaData]
    let store: MonitorStore
    var questionReplies: [QuestionReplyData] = []
    var body: some View {
        let displayedText = imageMessageText(
            text, hasPreview: media.contains { store.image($0.id) != nil }
        )
        .trimmingCharacters(in: .newlines)
        RightAlignedMessageLayout {
            VStack(alignment: .leading, spacing: 6) {
                if !questionReplies.isEmpty {
                    ForEach(Array(questionReplies.enumerated()), id: \.offset) { _, reply in
                        VStack(alignment: .leading, spacing: 5) {
                            Text(reply.question.trimmingCharacters(in: .newlines)).foregroundStyle(
                                dim.opacity(0.7))
                            Text(reply.answer.trimmingCharacters(in: .newlines)).foregroundStyle(
                                dim)
                        }.font(.system(size: 14)).textSelection(.enabled)
                    }
                } else if !displayedText.isEmpty {
                    Text(displayedText).font(.system(size: 14)).textSelection(.enabled)
                }
                if !media.isEmpty { MediaView(media: media, store: store) }
            }.foregroundStyle(dim).padding(.vertical, 8).padding(.horizontal, 11)
                .background(HumanMessageSurface())
        }
    }
}

struct RightAlignedMessageLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let child = subviews.first else { return .zero }
        let width = proposal.width ?? 400
        let size = child.sizeThatFits(.init(width: width * 0.75, height: nil))
        return CGSize(width: width, height: max(size.height, 23))
    }
    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        guard let child = subviews.first else { return }
        let size = child.sizeThatFits(.init(width: bounds.width * 0.75, height: nil))
        child.place(
            at: CGPoint(x: bounds.maxX - size.width, y: bounds.minY), proposal: .init(size))
    }
}
