import AppKit
import SwiftUI

enum FocusTarget: Hashable {
    case control(String)
    case header(String)
    case chat(String)
    case application(String)
    case destination(String)
    case action(String, String)
    case choice(String, String, String)
    case input(String, String)
    case submit(String)
    case compose(String)
    case stop(String)
    case autoAllow(String)
}

@MainActor final class FocusModel: ObservableObject {
    @Published var target: FocusTarget?
    @Published var reveal: String?
    @Published var geometryReveal: FocusTarget?
    var listButtons: [FocusTarget: RegisteredFocusButton] = [:]
    var chatButtons: [FocusTarget: RegisteredFocusButton] = [:]
    var repositoryButtons: [FocusTarget: RegisteredFocusButton] = [:]
    var settingsButtons: [FocusTarget: RegisteredFocusButton] = [:]
    var listFrames: [FocusTarget: CGRect] = [:]
    var chatFrames: [FocusTarget: CGRect] = [:]
    func clearRegisteredControls() {
        listButtons = [:]
        chatButtons = [:]
        settingsButtons = [:]
        repositoryButtons = [:]
        listFrames = [:]
        chatFrames = [:]
    }
}

struct Presentation: Codable {
    var drafts: [String: String] = [:]
    var answers: [String: [String: String]] = [:]
    var contexts: [String: String] = [:]
    var custom: [String: [String: String]]? = [:]
    var sendIDs: [String: String]? = [:]
}

@MainActor final class FooterModel: ObservableObject {
    @Published var usage: [UsageData] = []
    @Published var resets = ResetsData(
        generation: 0, phase: "idle", availableCount: nil, credits: nil, error: nil)
}

@MainActor final class SummaryModel: ObservableObject {
    @Published var text = ""
    @Published var version = ""
    @Published var available: ReleaseData?
    @Published var checked = false
}
