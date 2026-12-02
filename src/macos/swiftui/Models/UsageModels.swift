import Foundation

struct UsageData: Decodable, Equatable {
    var name: String
    var remaining: Int?
    var resetsAt: Int64?
    var minutes: Int?
    var rgb: [Int]
}

struct CreditData: Decodable, Equatable {
    var title: String
    var expiresAt: Int64?
}

struct ResetsData: Decodable, Equatable {
    var generation: UInt64
    var phase: String
    var availableCount: Int?
    var credits: [CreditData]?
    var error: String?
}

struct ReleaseData: Decodable, Equatable {
    var version: String
    var url: String
}

struct VersionsData: Decodable, Equatable {
    var current: String
    var available: ReleaseData?
    var checkedAt: UInt64?
    enum CodingKeys: String, CodingKey {
        case current, available
        case checkedAt = "checked_at"
    }
}
