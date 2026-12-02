import Foundation

struct ActionData: Decodable, Equatable, Identifiable {
    var id: String
    var label: String
    var detail: String
}

struct ChoiceData: Decodable, Equatable {
    var label: String
    var description: String
}

struct QuestionData: Decodable, Equatable, Identifiable {
    var id: String
    var title: String
    var choices: [ChoiceData]
    var freeform: Bool
    var secret: Bool
}

struct InteractionData: Decodable, Equatable {
    var command: String?
    var actions: [ActionData]
    var questions: [QuestionData]
}

struct RequestData: Decodable, Equatable {
    var autoAllowContext: String? = nil
    var context: String
    var body: String
    var interaction: InteractionData
    var busy: Bool
    var error: String?
}

struct SendData: Decodable, Equatable {
    var phase: String
    var error: String?
}

struct MediaData: Decodable, Equatable, Identifiable {
    var id: String
    var width: Int?
    var height: Int?
}

struct QuestionReplyData: Decodable, Equatable {
    var question: String
    var answer: String
}

struct HistoryMessage: Decodable, Equatable, Identifiable {
    var id: String
    var text: String
    var images: [MediaData]
    var role: String = "agent"
    var startedAt: String?
    var questionReplies: [QuestionReplyData] = []
    var isUser: Bool { role == "user" }

    enum CodingKeys: String, CodingKey { case id, text, images, role, startedAt, questionReplies }
    init(
        id: String, text: String, images: [MediaData], role: String = "agent",
        startedAt: String? = nil, questionReplies: [QuestionReplyData] = []
    ) {
        self.id = id
        self.text = text
        self.images = images
        self.role = role
        self.startedAt = startedAt
        self.questionReplies = questionReplies
    }
    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        id = try values.decode(String.self, forKey: .id)
        text = try values.decode(String.self, forKey: .text)
        images = try values.decode([MediaData].self, forKey: .images)
        role = try values.decodeIfPresent(String.self, forKey: .role) ?? "agent"
        startedAt = try values.decodeIfPresent(String.self, forKey: .startedAt)
        questionReplies =
            try values.decodeIfPresent([QuestionReplyData].self, forKey: .questionReplies) ?? []
    }
}

struct HistoryData: Decodable, Equatable {
    var messages: [HistoryMessage]
    var loading: Bool
    var exhausted: Bool
    var error: String?
}
