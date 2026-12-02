import SwiftUI

// Keep the button's label geometry stable while showing delivery progress.
struct SendingLabel: View {
    let text: String
    let busy: Bool
    var body: some View {
        Text(text).opacity(busy ? 0 : 1)
            .overlay {
                if busy { ProgressView().controlSize(.mini) }
            }
            .accessibilityLabel(text)
            .accessibilityValue(busy ? "Sending" : "")
    }
}
