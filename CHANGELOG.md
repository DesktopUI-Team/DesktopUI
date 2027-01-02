# Fixes and improvements

## Motion and refresh behavior
- Refine the Modern dock into a roomier floating glass shelf with clearer app hover feedback, while keeping existing apps, controls, and interactions.
- Keep motion details and motion profiles configurable when animation is disabled, reduced motion is enabled, or low-resource mode is active.
- Apply adaptive CPU, memory, and low-core effects only when their preference is enabled; make battery-related frame limits follow the selected power-saving policies.
- Cap main-dock animation scheduling at 30 FPS when adaptive lightweight effects are active, and label the existing in-process sampler thread as the Performance Runtime.
- Let the Adaptive activity profile follow the active display refresh rate while preserving explicit profile limits and the user's frame-rate cap.
- Correct the Settings search entry for the Windows battery-saver motion option.

## Control Center connectivity
- Keep Wi-Fi and Bluetooth radio switches available while their device lists are scanning.
- Route secondary-panel radio actions and confirmations through the panel that initiated them.
- Add a Connect action for paired Bluetooth devices that opens Windows Bluetooth settings, where Windows manages generic device connections.
- Show an error when Wi-Fi or Bluetooth workers cannot accept forget, disconnect, pairing, unpairing, or refresh requests.
- Report Wi-Fi scan timeouts and unconfirmed disconnects instead of treating them as successful, and surface unavailable media controls from secondary panels.
- Surface Windows radio-control initialization failures in Control Center.

## Code quality and regression coverage
- Remove unused declarations identified by the Rust compiler and correct stale regression-test expectations.
- Add regression coverage for power-saving effect limits, radio toggles during scans, and the paired-device Bluetooth settings action.
