import Foundation

struct ApplicationPreference: Decodable, Equatable, Identifiable {
    let id: String
    let name: String
    let iconPath: String?
    let enabled: Bool
    enum CodingKeys: String, CodingKey {
        case id, name, enabled
        case iconPath = "icon_path"
    }
}

struct AgentPreference: Decodable, Equatable, Identifiable {
    let id: String
    let name: String
    let status: String
    let detail: String
    let directory: String
    let next: String
    let failed: Bool
}

struct TelegramPreference: Decodable, Equatable {
    let connected: Bool
    let username: String
    let settingUp: Bool
    let paired: Bool
    let text: String
    let link: String?
}

struct RepositoryPreference: Decodable, Equatable, Identifiable {
    let name: String
    let path: String
    let worktreesCount: Int?
    let pullRequestsCount: Int?
    let lastScannedAt: UInt64?
    let inventoryError: String?
    var id: String { path }
}

struct RepositorySuggestionsData: Decodable, Equatable {
    let query: String
    let paths: [String]
    let error: String?
}

struct SettingsData: Decodable, Equatable {
    let repositorySuggestions: RepositorySuggestionsData?
    let repositories: [RepositoryPreference]?
    let repositoriesError: String?
    let applications: [ApplicationPreference]
    let login: String
    let animation: Bool
    let shortcutLabel: String?
    let error: String?
    let agents: [AgentPreference]
    let agentBusy: Bool
    let agentNote: String
    let telegram: TelegramPreference
}

struct RemoteData: Decodable, Equatable {
    let status: String?
    let url: String?
    let error: String?
    let tokenSaved: Bool?
    let clientInstalled: Bool?
}

struct WebDevice: Decodable, Equatable, Identifiable {
    let id: UInt64
    let name: String
    let remote: Bool
}

struct WebData: Decodable, Equatable {
    let running: Bool
    let urls: [String]?
    let pairingLinks: [String]?
    let pairingExpiresIn: UInt64?
    let devices: [WebDevice]?
    let tunnel: RemoteData?
    let ngrok: RemoteData?
    let tuna: RemoteData?
}
