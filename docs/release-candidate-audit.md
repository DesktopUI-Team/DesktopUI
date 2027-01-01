# Release candidate audit and validation

This is a source-level preliminary review, not certification. Run on a disposable Windows VM before publishing.

| Area | Existing implementation / change | Required validation |
|---|---|---|
| Native TopBar | Native action validator now accepts calendar and widgets; per-monitor retry backoff | Toggle all widgets, GPU reset, monitor disconnect, verify fallback |
| Settings | Coalescing writer, atomic storage and backups; queue regression test | Kill during write, reboot, verify last committed snapshot and backup |
| Recovery | Existing --restore-taskbar, recovery journal and watchdog | Freeze and kill process, restart Explorer, confirm taskbar and work area |
| Uninstall | Existing SafeMaintenance and startup removal | Silent and interactive uninstall, verify no running workers or startup entries |
| Update | Existing installer and verification | Interrupt installation and test rollback; do not assume transactional recovery |
| Gaming | Existing fullscreen detection and gaming optimization | Fullscreen games, borderless windows, resume and idle CPU |
| Accessibility | Existing reduced motion and high contrast | Narrator, keyboard-only traversal, touch, focus order and contrast |
| DPI | Existing monitor-aware geometry | 100, 125, 150, 200, 250, 300 percent, mixed DPI, unplug monitor |
| Notifications | Shell notification-state check for calendar reminders | Focus Assist / Do Not Disturb variants; API is not a complete DND query |
| Calendar | Existing date marks and notes | Timed events, recurrence and ICS import/export remain unimplemented |

## API review gates

- RegisterHotKey, GetLocalTime, SHQueryUserNotificationState, Direct2D and DirectComposition are documented APIs; their use alone does not establish Store compliance.
- Review taskbar window hiding, keyboard interception, undocumented device controls and Explorer integration separately. Disable unsupported behavior in Store builds until reviewed.
- Verify consent, reversibility, startup behavior and installer signing against current Store policy.
- Run Windows certification tooling against the actual distribution package.

## Performance checks

Record idle CPU, working set, startup latency and launcher latency on the same hardware and configuration before and after each release. Existing CI tests are not a substitute for runtime benchmarks. No performance claims are certified by this patch.
