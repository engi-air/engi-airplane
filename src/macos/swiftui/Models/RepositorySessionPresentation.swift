import Foundation

extension RepositoryEntry {
    var sessionPresentation: SessionData {
        let pr = pullRequests.first
        let local = worktree?.local
        let status = PullRequestStatusData(
            pullRequest: pr.map { value in
                PullRequestData(
                    number: value.number, title: value.title, url: value.url, base: value.base,
                    state: value.state, review: value.details?.review,
                    newComments: value.details?.newComments,
                    localChanges: local?.dirty == true,
                    localDiff: local.map {
                        LocalDiffData(
                            ahead: $0.ahead ?? 0, added: $0.added ?? 0, removed: $0.removed ?? 0)
                    })
            },
            checkedAt: 0, loading: false, error: nil, localError: nil)
        var page = history
        page?.messages = Array(history?.messages.dropLast() ?? [])
        let latest = history?.messages.last
        return SessionData(
            pullRequest: status, id: id, title: title, application: "", status: "idle",
            message: latest?.text
                ?? (savedSession == nil
                    ? "No messages yet"
                    : history?.exhausted == true ? "No saved messages found" : ""),
            progress: nil,
            directory: directory ?? "", branch: branch, model: nil, live: false, canSend: false,
            finished: nil, request: nil, stopping: false, stopError: nil, sends: [:],
            canStop: false,
            iconPath: nil, images: latest?.images ?? [], history: page,
            recentMessages: latest.map { [$0] })
    }
    var localIndicators: PullRequestStatusData {
        if !pullRequests.isEmpty { return sessionPresentation.pullRequest! }
        let local = worktree?.local
        return PullRequestStatusData(
            pullRequest: PullRequestData(
                number: 0, title: "", url: "", base: nil, review: nil, newComments: nil,
                localChanges: local?.dirty == true,
                localDiff: local.map {
                    LocalDiffData(
                        ahead: $0.ahead ?? 0, added: $0.added ?? 0, removed: $0.removed ?? 0)
                }),
            checkedAt: 0, loading: false, error: nil, localError: nil)
    }
}
