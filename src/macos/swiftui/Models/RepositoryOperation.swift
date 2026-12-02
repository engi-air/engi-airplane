import Foundation
struct RepositoryFile: Decodable, Equatable, Identifiable {
    let path: String
    let status: String
    let oldPath: String?
    var id: String { path }
}
struct RepositoryChoice: Decodable, Equatable, Identifiable {
    let id: String
    let title: String
    let destructive: Bool
}
struct RepositoryPlan: Decodable, Equatable, Identifiable {
    let id: String
    let candidate: String
    let operation: String
    let title: String
    let path: String
    let branch: String?
    let head: String
    let remoteBranch: String?
    let originHead: String?
    let warnings: [String]?
    let files: [RepositoryFile]
    let choices: [RepositoryChoice]
    let messageRequired: Bool
}
struct RepositoryOperation: Decodable, Equatable {
    let phase: String
    let plan: RepositoryPlan?
    let message: String?
    let error: String?
    var visible: Bool { !phase.isEmpty || error != nil }
    var busy: Bool { phase == "planning" || phase == "running" }
}
struct RepositoryLocalState: Decodable, Equatable {
    let dirty: Bool?
    let ahead: UInt64?
    let added: UInt64?
    let removed: UInt64?
    let binaryFiles: [String]
    let error: String?
}
struct RepositoryWorktree: Decodable, Equatable {
    let available: Bool?
    let prunable: String?
    let locked: Bool
    let local: RepositoryLocalState?
}
struct RepositoryReview: Decodable, Equatable {
    let review: String?
    let newComments: Bool?
    let checkedAt: UInt64
    let error: String?
}
