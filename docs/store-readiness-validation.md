# Windows readiness validation (pending)

Existing source includes an independent recovery watcher, taskbar recovery journal, adaptive frame budget, inactive-display policy, and compatibility scanner. Do not replace these without Windows tests.

## Release gates
- Run cargo fmt, cargo check and cargo test on Windows. The existing release build runs the Rust test suite; counter and activity regression tests are included in this patch.
- Test 100, 125, 150, 175, 200, 225, 250 and 300 percent scaling on single and mixed-DPI monitors; verify no clipped controls and correct hit targets.
- Test Tab, Shift+Tab, Enter, Space, Escape and arrow navigation with Narrator; verify focus and accessible names in native TopBar and dock as well as egui windows.
- Test touch taps, swipes, long press, drag cancellation and scrolling on real hardware.
- Measure idle CPU, memory, wakeups, startup and launcher latency on the same hardware before and after changes. Unit tests do not measure runtime performance.
- Kill the dock process while replacement is active; verify the independent watcher restores the taskbar. Repeat during Explorer restart, sleep/resume and uninstall.
- Review all Windows integrations against documented APIs and current Store policies, particularly taskbar hiding, keyboard hooks, radio controls, native overlays and update distribution. Disable unsupported functionality in the Store build.
- Test coexistence with customization tools; never terminate third-party processes automatically.

## Remaining implementation
Automatic workspace profiles, full accessibility, comprehensive gestures, TopBar resource widgets, expanded independent recovery and full API audit are not completed by this patch.
