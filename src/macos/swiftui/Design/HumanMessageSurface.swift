import SwiftUI

/// Shared surface for sent human messages and the inactive message composer.
struct HumanMessageSurface: View {
    var body: some View {
        RoundedRectangle(cornerRadius: 12).fill(Color.purple.opacity(0.04))
            .overlay(
                RoundedRectangle(cornerRadius: 12).strokeBorder(
                    dim.opacity(0.15), lineWidth: 0.5))
    }
}
