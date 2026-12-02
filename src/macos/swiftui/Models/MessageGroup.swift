import Foundation

// Presentation grouping only. Provider message IDs and image order stay intact
// in the wire model; a text block always separates neighboring image runs.
struct MessageGroup: Identifiable {
    let id: String
    var text: String
    var images: [MediaData]
    var role: String = "agent"
    var questionReplies: [QuestionReplyData] = []
    var isUser: Bool { role == "user" }
    var newestFirstImages: [MediaData] { images.reversed() }

    static func consecutiveImages(_ messages: [HistoryMessage]) -> [MessageGroup] {
        var groups: [MessageGroup] = []
        for message in messages {
            let text =
                message.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                ? "" : message.text
            guard !text.isEmpty || !message.images.isEmpty else { continue }
            let imageOnly =
                text.isEmpty || text.trimmingCharacters(in: .whitespacesAndNewlines) == "[Image]"
            if imageOnly, !message.images.isEmpty, groups.last?.images.isEmpty == false,
                groups.last?.role == message.role
            {
                groups[groups.count - 1].images.append(contentsOf: message.images)
            } else {
                groups.append(
                    .init(
                        id: message.id, text: text, images: message.images, role: message.role,
                        questionReplies: message.questionReplies))
            }
        }
        return groups
    }
}
