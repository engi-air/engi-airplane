import Foundation

struct SessionData: Decodable, Equatable, Identifiable {
    var pullRequest: PullRequestStatusData? = nil
    var autoAllow: [AutoAllowRuleData]? = nil
    var autoAllowError: String? = nil
    var canAutoAllow: Bool? = nil
    var id: String
    var title: String
    var application: String
    var status: String
    var message: String
    var progress: String?
    var directory: String
    var branch: String?
    var model: String?
    var live: Bool
    var canSend: Bool
    var finished: UInt64?
    var request: RequestData?
    var stopping: Bool
    var stopError: String?
    var sends: [String: SendData]
    var canStop: Bool
    var iconPath: String?
    var images: [MediaData]
    var history: HistoryData?
    var recentMessages: [HistoryMessage]? = nil
    var allImages: [MediaData] {
        var result = images
        for message in history?.messages ?? [] { result.append(contentsOf: message.images) }
        for message in recentMessages ?? [] { result.append(contentsOf: message.images) }
        return result
    }
    var directoryLabel: String { (directory as NSString).abbreviatingWithTildeInPath }
}

extension SessionData {
    mutating func patch(_ fields: [String: Field]) throws {
        if let value = fields["pullRequest"] {
            pullRequest = try value.decode(PullRequestStatusData?.self)
        }
        if let value = fields["autoAllow"] {
            autoAllow = try value.decode([AutoAllowRuleData].self)
        }
        if let value = fields["autoAllowError"] { autoAllowError = try value.decode(String?.self) }
        if let value = fields["canAutoAllow"] { canAutoAllow = try value.decode(Bool.self) }
        if let value = fields["title"] { title = try value.decode(String.self) }
        if let value = fields["application"] { application = try value.decode(String.self) }
        if let value = fields["status"] { status = try value.decode(String.self) }
        if let value = fields["message"] { message = try value.decode(String.self) }
        if let value = fields["progress"] { progress = try value.decode(String?.self) }
        if let value = fields["directory"] { directory = try value.decode(String.self) }
        if let value = fields["branch"] { branch = try value.decode(String?.self) }
        if let value = fields["model"] { model = try value.decode(String?.self) }
        if let value = fields["live"] { live = try value.decode(Bool.self) }
        if let value = fields["canSend"] { canSend = try value.decode(Bool.self) }
        if let value = fields["finished"] { finished = try value.decode(UInt64?.self) }
        if let value = fields["request"] { request = try value.decode(RequestData?.self) }
        if let value = fields["stopping"] { stopping = try value.decode(Bool.self) }
        if let value = fields["stopError"] { stopError = try value.decode(String?.self) }
        if let value = fields["sends"] { sends = try value.decode([String: SendData].self) }
        if let value = fields["canStop"] { canStop = try value.decode(Bool.self) }
        if let value = fields["iconPath"] { iconPath = try value.decode(String?.self) }
        if let value = fields["images"] { images = try value.decode([MediaData].self) }
        if let value = fields["history"] { history = try value.decode(HistoryData?.self) }
        if let value = fields["recentMessages"] {
            recentMessages = try value.decode([HistoryMessage]?.self)
        }
    }
}

struct AutoAllowRuleData: Decodable, Equatable, Identifiable {
    var id: String
    var question: String
}
