import AppKit
import SwiftUI

func imageMessageText(_ text: String, hasPreview: Bool) -> String {
    hasPreview && text.trimmingCharacters(in: .whitespacesAndNewlines) == "[Image]" ? "" : text
}

struct MessageBlock: View {
    let message: String
    let media: [MediaData]
    let store: MonitorStore
    let first: Bool
    var isUser = false
    var questionReplies: [QuestionReplyData] = []
    var body: some View {
        let text = imageMessageText(
            message, hasPreview: media.contains { store.image($0.id) != nil })
        VStack(alignment: .leading, spacing: 8) {
            if isUser {
                UserMessage(
                    text: message, media: media, store: store, questionReplies: questionReplies)
            } else {
                if !text.isEmpty { MessageView(markdown: text).equatable() }
                MediaView(media: media, store: store)
            }
        }.frame(maxWidth: .infinity, alignment: .leading).padding(.leading, 17)
            .anchorPreference(key: MessageMarkers.self, value: .bounds) {
                first && !isUser ? [] : [MessageMarker(bounds: $0, isUser: isUser)]
            }
    }
}
