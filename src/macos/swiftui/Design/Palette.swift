import AppKit
import SwiftUI

let dim = Color(
    nsColor: NSColor(
        name: nil,
        dynamicProvider: {
            $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                ? NSColor(srgbRed: 0.68, green: 0.64, blue: 0.77, alpha: 1)
                : NSColor(srgbRed: 0.40, green: 0.37, blue: 0.48, alpha: 1)
        }))
let ink = Color(nsColor: NSColor.labelColor)
let green = Color(
    nsColor: NSColor(
        name: nil,
        dynamicProvider: {
            $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                ? NSColor(srgbRed: 0.25, green: 0.95, blue: 0.67, alpha: 1)
                : NSColor(srgbRed: 0.08, green: 0.50, blue: 0.29, alpha: 1)
        }))
let amber = Color(
    nsColor: NSColor(
        name: nil,
        dynamicProvider: {
            $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                ? NSColor(srgbRed: 1, green: 0.72, blue: 0.35, alpha: 1)
                : NSColor(srgbRed: 0.81, green: 0.47, blue: 0.04, alpha: 1)
        }))
// Colors and layers follow src/web/monitor.css and macos/visual.rs.
func rgb(_ hex: UInt32) -> Color {
    Color(
        red: Double((hex >> 16) & 255) / 255, green: Double((hex >> 8) & 255) / 255,
        blue: Double(hex & 255) / 255)
}

let keyFocus = Color(
    nsColor: NSColor(
        name: nil,
        dynamicProvider: { appearance in
            appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                ? NSColor(srgbRed: 199 / 255, green: 181 / 255, blue: 1, alpha: 1)
                : NSColor(srgbRed: 120 / 255, green: 96 / 255, blue: 188 / 255, alpha: 1)
        }))
