import Foundation

struct RepositorySavedSession: Decodable, Equatable {
    let id: String
    let title: String
    let directory: String
    let branch: String?
    let updatedAt: Int64
}
struct RepositoryPullRequest: Decodable, Equatable, Identifiable {
    let number: UInt64
    let title: String
    let url: String
    let branch: String
    let headRepository: String
    let base: String
    let state: String?
    let details: RepositoryReview?
    let draft: Bool
    var id: String { url }
}
struct RepositoryEntry: Decodable, Equatable, Identifiable {
    let id: String
    let kind: String
    let title: String
    let repository: String
    let repositoryName: String
    let directory: String?
    let branch: String?
    let savedSession: RepositorySavedSession?
    let worktree: RepositoryWorktree?
    let pullRequests: [RepositoryPullRequest]
    let error: String?
    var history: HistoryData? = nil
    var subtitle: String {
        switch kind {
        case "resume": return "Saved Codex session"
        case "pull_request": return "New session · No local worktree"
        default: return "New session · Worktree"
        }
    }
}
