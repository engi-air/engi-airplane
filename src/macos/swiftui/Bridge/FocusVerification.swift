import AppKit

@MainActor func verifyAllButtonFocus(_ store: MonitorStore) -> Bool {
    // Read the mounted production view's registry, not a parallel list of controls.
    guard store.focus.listButtons.count >= 4,
        store.focus.listButtons.keys.contains(where: {
            if case .control = $0 { return true }
            return false
        }),
        !store.focus.listButtons.keys.contains(where: {
            if case .compose = $0 { return true }
            return false
        })
    else { return false }
    let probe = MonitorStore(context: nil, emit: { _, _, _ in true })
    var count = 0
    let action = FocusAction()
    action.perform = { count += 1 }
    let button = FocusTarget.control("safe-fixture-button")
    probe.focus.listButtons[button] = RegisteredFocusButton(
        frame: CGRect(x: 0, y: 0, width: 40, height: 28), enabled: true, action: action)
    probe.activate(button)
    guard count == 1, probe.targets.contains(button) else { return false }
    probe.focus.listButtons[button]?.enabled = false
    probe.activate(button)
    guard count == 1, !probe.targets.contains(button) else { return false }
    probe.focus.clearRegisteredControls()
    return probe.focus.listButtons.isEmpty
}
