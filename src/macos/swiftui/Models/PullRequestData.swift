import Foundation

struct PullRequestStatusData: Decodable, Equatable {
    var pullRequest: PullRequestData?
    var checkedAt: UInt64
    var loading: Bool
    var error: String?
    var localError: String?
    var hasIndicators: Bool {
        guard let pr = pullRequest else { return false }
        return pr.state == "merged" || pr.state == "closed"
            || ["waiting", "missing", "approved", "changes"].contains(pr.review ?? "")
            || pr.newComments == true || pr.localChanges == true
            || error != nil || localError != nil
    }
    enum CodingKeys: String, CodingKey {
        case pullRequest = "pull_request"
        case checkedAt = "checked_at"
        case loading, error
        case localError = "local_error"
    }
}
struct PullRequestData: Decodable, Equatable {
    var number: UInt64
    var title: String
    var url: String
    var base: String?
    var state: String? = nil
    var review: String?
    var newComments: Bool?
    var localChanges: Bool?
    var localDiff: LocalDiffData?
    enum CodingKeys: String, CodingKey {
        case number, title, url, base, state, review
        case newComments = "new_comments"
        case localChanges = "local_changes"
        case localDiff = "local_diff"
    }
}

struct LocalDiffData: Decodable, Equatable {
    var ahead: UInt64
    var added: UInt64
    var removed: UInt64
}
