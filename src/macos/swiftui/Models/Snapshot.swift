import Foundation

struct Snapshot: Decodable {
    var revision: UInt64
    var version: String
    var error: String?
    var repositoryAction: RepositoryOperation?
    var repositoryEntries: [RepositoryEntry]?
    var sessions: [SessionData]
    var versions: VersionsData
    var usage: [UsageData]
    var resets: ResetsData
    var settings: SettingsData
    var web: WebData?
    var webBusy: Bool?
}
indirect enum Field: Codable {
    case null
    case string(String)
    case bool(Bool)
    case int(Int64)
    case uint(UInt64)
    case number(Double)
    case array([Field])
    case object([String: Field])
    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() {
            self = .null
        } else if let v = try? c.decode(Bool.self) {
            self = .bool(v)
        } else if let v = try? c.decode(Int64.self) {
            self = .int(v)
        } else if let v = try? c.decode(UInt64.self) {
            self = .uint(v)
        } else if let v = try? c.decode(Double.self) {
            self = .number(v)
        } else if let v = try? c.decode(String.self) {
            self = .string(v)
        } else if let v = try? c.decode([Field].self) {
            self = .array(v)
        } else {
            self = .object(try c.decode([String: Field].self))
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .string(let v): try c.encode(v)
        case .bool(let v): try c.encode(v)
        case .int(let v): try c.encode(v)
        case .uint(let v): try c.encode(v)
        case .number(let v): try c.encode(v)
        case .array(let v): try c.encode(v)
        case .object(let v): try c.encode(v)
        }
    }

    func decode<T: Decodable>(_ type: T.Type) throws -> T {
        try JSONDecoder().decode(type, from: JSONEncoder().encode(self))
    }
}

struct Envelope: Decodable { let delta: Bool? }
struct RowDelta: Decodable {
    let id: String
    let fields: [String: Field]
}
