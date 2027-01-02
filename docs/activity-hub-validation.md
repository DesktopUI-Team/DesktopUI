# DesktopUI Activity Hub: staged Windows validation

**Source patch, not a verified release.** No Windows build or hardware runtime
test was available in the editing environment. The existing installer and
README still target Windows 11 build 22000 or newer. Many of the underlying
Win32/WinRT features also exist on Windows 10, but that does not establish
whole-app compatibility. Verify Windows 10 separately before widening the
installer and support policy.

## Architecture

The root Rust/egui dock still owns settings, startup, recovery, window snapshots
and background workers. Both native C++ and compatibility status renderers now
submit only the status groups. The notch is a dedicated small, non-activating
egui viewport, normally 196 × 38 device-independent points while idle; it expands to
344 points on music playback and up to 380 points when hovered, if space permits. It occupies the top edge, independently of the
30-point AppBar reservation. A shared row-based silhouette matches its native
input region. Narrow displays omit status items that would occupy its protected
center gap. Only the visible shape receives pointer input. The notch has its own
visibility policy; desktop-only status groups and suspended secondary docks
do not hide it. The shared foreground sample detects a covering fullscreen
window (including maximized borderless windows) on its own display. TopBar
disable, safe mode, presentation and recovery gating still apply.

The expanded Control Center uses a fixed 448 × 540 point viewport (bounded by
the monitor), anchored at the same top edge. The native silhouette grows from
the clicked notch dimensions; the compact notch is hidden only once the panel
has taken over. The compact frame returns before the closing panel retires,
with a bounded handoff timeout. The reveal uses 320 ms opening and 270 ms
closing, measured by elapsed time, with eased geometry and a content crossfade.
The first part draws only the compact surface and a background quad before
laying out active controls. Optional glass is applied at least 140 ms after
the reveal has settled.
Only the short animation requests display-aware repaint intervals; the existing
foreground polling cadence is unchanged. The optional DWM backdrop adopts
the same shape at rest. Native shape bands skip the straight middle and cached
notch geometry avoids rebuilding unchanged regions. The
existing click-away hook is active only while the popup is open; it never
consumes clicks or stores input. Reduced motion, low-resource preferences,
fullscreen detection and taskbar recovery are retained. No new process, tray
icon, driver, service or startup entry.

## Customization and resource policy

Open Settings > Desktop & Dock > TopBar, then the Notch size and motion cards.
Defaults remain 196 × 38 logical points, plus 148 points during playback and
hover expansion enabled. Allowed values are 128–280 wide, 30–64 high,
0–168 additional music width and 50–180% motion speed. The shared settings
model clamps input and the existing protected settings writer persists it.
The actual notch may be narrower where status groups or display size limit
the center space. The Control Center still has a 448-point maximum width.

Adaptive automatically uses a lighter effect on machines reporting no more
than four available CPU threads or existing sampled memory pressure.
Smooth uses the full crossfade, Fast shortens the same animation,
Lightweight samples animated window geometry at no more than 30 Hz and
uses a single media layer, while Off snaps immediately. Low-resource and
reduced-motion settings retain priority. All animated profiles still honor
the configured frame cap and display refresh rate. Lightweight skips native
glass and delays the Control Center widget tree; pending controls cannot act
until the reveal is nearly complete. The native placement check and
foreground identity query are cached for at most 250 ms, with immediate
rechecks for new handles, changed placements and observed app switches.
No new polling worker is added.

When music is playing, the expanded hover surface offers a direct pause
button if the Windows session reports that it supports the action and there
is enough room. The request is bound to the same media source and waits for
the ordinary Windows media readback, rather than changing the displayed
play state optimistically.

| Additional check | Expected behavior |
| --- | --- |
| Persistence | Change all six controls, restart normally and reopen Settings. Verify size, profile, speed and hover preference persist. Reset notch settings, restart again, and confirm the original defaults. |
| Geometry | Try minimum and maximum size/expansion at 100–300% scaling, including narrow secondary monitors. No overlap with surviving status items or input outside the drawn shape. |
| Motion | Compare Adaptive, Smooth, Fast, Lightweight and Off. Try 50%, 100% and 180% speed. Reverse an expansion mid-flight; final dimensions must match exactly. Global reduced-motion and gaming preferences still take precedence. |
| Media | Start, stop and rapidly switch tracks; title and artwork stay matched. Hover to pause a capable session, and switch players just before clicking to verify the action does not target a different player. |
| Popup | Repeatedly open/close the panel, including fast outside clicks and Escape. Clicking a tile during the first part of the reveal must not trigger a system action. Confirm a fresh panel still responds once open. |
| Performance | Compare idle CPU, working set, GPU and first-open latency on the N150 or similar low-end Windows PC using Adaptive and Lightweight versus Smooth. Test dock icon magnification during playback transitions. Record measured results; a geometry update cap is not a guarantee of overall FPS or zero lag. |

## Theme and song change validation

Settings > Desktop & Dock > TopBar > Notch & Control Center — colors exposes
five RGB pickers plus a background-link switch. Test independent bright
and dark colors, matching colors, exact black, and low-contrast accents.
The static preview should match settled colors; text and indicators choose
a contrasting color when necessary. An exact black notch is translated to
opaque near-black to avoid its native color key. A custom Control Center
palette is opaque rather than tinted by Windows glass; the default palette
still uses the optional glass after the reveal. Verify preferences persist
after restarting and reset separately from notch size and motion.

During a playing track, skip forward and backward, including long titles,
artists and songs with missing thumbnails. The old cover stays paired
with the old song, the new cover with the new song. Repeated skips retain
at most one outgoing snapshot; late artwork must not restart the song or
width animation. Test the expanded card as well as the compact notch,
pause/resume, rapidly switch media applications and use the hover pause
button. Reduced-motion and Off must skip the transition; Lightweight must
draw only one song layer. Repeatedly open/close with mismatched notch and
panel colors and verify the geometry is continuous and the tint blends
without a first-frame flash. Check Escape, outside clicks, fullscreen,
DPI changes and dock responsiveness. Measure working set/GPU allocations
after rapid skips and Control Center use on a low-end laptop; no measured
performance result is asserted by the source patch.

## Test in order

Use Floating mode first. Enable TopBar. Repeat with Native TopBar Beta off/on.
After each stage, click a pinned app, open the launcher, open Settings, and
check that the dock still responds. In a disposable environment with saved work,
repeat in Replacement mode and verify exit/crash taskbar restoration.

| Stage | Procedure and expected behavior |
| --- | --- |
| 1 — surface | Enable TopBar, first with no music. A distinct dark, wide 38-point-deep cutout should appear at the top center, extending below the status strip, with curved shoulders and rounded lower corners. Hover and move away. Repeat with Native TopBar Beta both off and on; maximize and Snap an ordinary app and confirm the notch stays visible. Disable Keep status icons above applications; the notch must remain visible. Alt-Tab repeatedly, including to an ordinary always-on-top window. Check secondary displays with inactive-dock suspension enabled. Click outside the visible silhouette and in lower cutout corners: the underlying app receives the click, idle focus is retained. At 100–300% scaling, verify the notch doesn't overlap status items. |
| 2 — reveal | Click the notch: the surface should widen and grow down from the same top edge, with no detached popup or second visible notch. Click Close, press Esc, or click another app to collapse; the outside click must still reach its target. Rapidly open/close and confirm there is no black gap, flash, or duplicate shape during handoff. Compare first-open and repeated-open latency on the target laptop, including 100%, 150% and 300% DPI and with music playing. Confirm the Control Center is interactive once the reveal finishes, before optional glass is applied. Change DPI, and toggle reduced motion/low-resource mode. With reduced motion, transitions should snap. Verify that opening the panel while the dock is auto-hidden retains the independent reveal. |
| 3 — layout | Switch dark/light themes; the notch and expanded dark panel should remain one consistent material. Confirm the player card is above Wi-Fi/Bluetooth and two-column tiles; at narrow widths the tiles stack and controls can scroll. Tab through buttons/sliders and press Esc. DWM backdrop is requested only on the settled panel when configured, with the same silhouette; unsupported builds use readable dark tint. Disconnect/reconnect a secondary monitor with the panel open. |
| 4 — Wi-Fi | With permission, enable/disable and verify actual status in Windows Settings. Cancel/deny a request: the prior state must remain, with error/fallback. Toggle outside DesktopUI and reopen the hub. Do not disable the connection supporting a remote session. |
| 5 — Bluetooth | Change the system radio, verify Windows reports the same state. Connect/disconnect a real device and allow the worker time to refresh. If permission or hardware is unavailable the link opens Windows Settings. |
| 6 — Night light / Do Not Disturb | Both are links, not fake stateful switches. Verify the matching Windows Settings page opens. Change options there and confirm the app does not claim an unverifiable on/off value. |
| 7 — Brightness | On the selected hardware-supported display, read and change a small amount; verify a hardware readback. Change from outside DesktopUI and allow the open panel's five-second refresh. Test unsupported hardware, another monitor, unplugging and denial. Microsoft cautions that DDC/CI is firmware-specific: do not assume every external monitor works. When unavailable, use Windows Display Settings or the physical monitor menu. |
| 8 — Audio | Set a low safe volume, move the slider and toggle mute; compare Windows volume UI. Change the value outside DesktopUI. Switch output in Windows Sound Settings and reopen the hub; current device name should reflect the default endpoint. |
| 9 — Media | Start a track while the pointer is away from the TopBar; the hub should expand smoothly over roughly 390 ms and fade in the real title, artist and cover if the player publishes one. Hover for the wider view; pause or stop to fade the outgoing track out and contract over roughly 340 ms to restore idle/charging/timer. Rapidly resume halfway through; neither the width nor the opacity should jump. Hover changes should finish sooner than full playback transitions. Rapidly skip tracks and switch between a paused selected player and a genuinely playing app; verify old artwork never appears beside new metadata. If artwork is missing or delayed, the title appears first with the neutral music icon. Test dock clicks, magnification, auto-hide and launcher interaction during the transition, and repeat in native and compatibility renderers. Try reduced motion and 100–300% display scaling. Play/pause/previous/next only as supported by that session. Disable Widgets > Now Playing and confirm the live activity disappears. |
| 10 — Battery and screenshot | Compare with Windows battery status, plug/unplug AC on a laptop, test on a desktop without a battery. Screenshot closes the hub before sending Windows' normal Win+Shift+S shortcut; no background capture. |
| 11 — Fullscreen / idle | Test a real fullscreen game and full-screen video on each configured monitor. Check exclusive and borderless fullscreen (including maximized borderless games). Verify the notch hides on the covering monitor even if fullscreen status icons are enabled, while the notch on another configured monitor remains visible. Alt-Tab back to an ordinary app and confirm it returns. Check CPU, memory and GPU over an idle interval (with/without media), compare to baseline, and inspect graphics resources after repeatedly opening the hub. |
| 12 — process lifetime | Follow `dock-lifecycle-validation.md`. Launch an app slowly; bounce should stop at a matching window or reported failure, with a notice if no such window appears within 45 seconds. Close the last window of a tray app and verify the icon/dot persists while the original process lives, then exit it through its tray menu. Test several windows and minimize/restore, close-all confirmation and app save prompts. |

## API and fallback notes

- Wi-Fi/Bluetooth: documented Windows.Devices.Radios API with permission and
  device-state refresh; policy/hardware can deny a request.
- Volume: Core Audio endpoint APIs and existing notification/poll worker; audio
  output selection opens `ms-settings:sound` rather than an undocumented
  default-endpoint setter.
- Brightness: existing Win32 Monitor Configuration API capability checks and
  WMI fallback on a single-display configuration. The panel only offers the
  slider for the selected display and a real successful hardware reading.
  No fabricated readbacks. Windows display settings and the monitor's own
  control menu are the fallbacks.
- Windows Do Not Disturb / Focus Assist and Night light: public settings-page
  links. The older dock Quick Settings path retains its existing UI Automation
  behavior; the new hub does not call it.
- Media: Windows global media session API. Apps that do not publish media
  metadata cannot be represented as a live track. No audio capture or
  simulated audio levels.
- Windows can restrict foreground activation, protected process queries,
  screenshots and other applications' windows. No bypass or forced process
  termination; apps can implement their own quit, background and reopen rules.
- No Apple artwork, proprietary interface assets, new data destinations, or
  installer/updater policy changes. The notch-like surface has its own
  DesktopUI shape rather than reproducing an existing proprietary interface.

## Custom material and performance checks

1. In Desktop & Dock > TopBar, independently set the notch and Control Center opacity to 75%, 90% and 100%. Use light and dark custom colors against moving windows or a colorful desktop. Check legibility, the top-edge shape, clicks through cutout corners, and persistence after exit/restart. At 100% opacity the background is not visible. On the compact native renderer, the whole shape (including text) is affected by constant opacity; the expanded panel uses a tinted surface behind opaque controls.
2. Try Off, Automatic and Frosted blur at less than 100% opacity. Automatic follows the existing Control Center glass preference and resource policy; Frosted requests the documented Windows Acrylic backdrop when supported and idle. Windows owns the actual blur radius. Check Windows 11 22H2 and newer, and unsupported builds: the fallback must preserve transparency and usable controls without an extra interactive window.
3. Repeat open/close, hover and rapid track changes under all nine motion profiles, at 50%, 100% and 180% speed. Check exact final size, no duplicate surface, no persistent backdrop, no overshoot, and reduced-motion behavior. With Lightweight or a four-thread system, check the 30 Hz geometry cap and single-layer media transitions.
4. In a controlled Windows test, sustain CPU activity above 85% for at least two valid samples and confirm reduced effects; remove the load and allow three readings below 60% before full effects return. Exercise memory pressure, battery saving, gaming, safe mode, suspension/resume and fullscreen. The performance worker should sleep between coalesced requests, and normal dock/launcher interaction must continue.
5. Compare median and tail open latency, idle CPU/GPU, private bytes, threads, GDI/USER handles and repeated open-close behavior against the previous release. Check for orphan backdrop windows after disabling TopBar, removing a monitor, emergency restoration or exit. No new persistent process/service should appear. Record measurements before claiming a performance improvement.

## Studio dock and customizable activity content

- Apply the update over the preceding notch-materials patch. Start in Floating mode, with TopBar enabled. Confirm the existing Modern style now renders as Studio. Check Compact, Comfortable and Large presets, light/dark, custom tint and all four edges; compare the preview to the real dock. Legacy materials remain selectable. Check 100%, 150%, 200% and 300% scaling, including a narrow work area and a large icon size.
- Open Settings and Calendar; verify the primary dock places them in the trailing utilities group. Hide the Settings shortcut, then reopen Settings through the dock's context menu or launcher. Check that an open window remains accessible, and that the shortcut disappears again when closed. Try an empty dock, many pinned apps, running unpinned apps, minimized app tiles, tray, and scroll overflow. Ensure no app click launches the wrong window when utility visibility changes. Repeat on secondary displays and with auto-hide.
- Verify focus highlights and running marks against real process/window state; toggle window-count badges without changing notification badges. Drag pinned items, launch, minimize, hide, restore and close apps, test preview clicks, and verify the taskbar is restored on normal exit and simulated crash in a disposable Windows environment.
- Set notch idle mode to each of Controls, Clock, Battery and Icon only. Start music, disable artwork/artist/pause features and check that the compact display changes without altering the Control Center media controls. Start a real countdown and plug/unplug power; toggle charging/timer content independently. Disable the master widgets and verify their data is not displayed. Use a desktop without a battery to verify the idle fallback.
- Reorder all nine Control Center blocks, including moving volume above media, moving connectivity tiles between full-width blocks, and hiding all blocks. Confirm reading order at narrow and wide widths, keyboard navigation of earlier/later buttons, real actions after rearranging, and that Layout remains reachable. Restore defaults and restart to confirm saved settings persist.
- Compare the old and new builds on low-end hardware. Confirm the existing CPU/memory sampler limits scheduled animation frames under pressure and the extra native glass disappears. Inspect repeated opening, icon hover, idle memory, CPU, GPU and window handles; no added persistent process should appear. Do not report zero lag without measurements.

## Dock motion and low-end performance
- Apply over the Studio dock patch and retain the existing configuration. Test opening and closing unpinned apps, slow launches, an app already running in the background, rapidly reopening a closing app, and multiple simultaneous windows. Expect gradual slot growth and shrink, a lift that eases to rest on readiness, and a dot only for actual running state. An app that retains its process may correctly retain a dock icon.
- Sweep the pointer quickly over the first, middle and last icons; enter and leave rapidly. While icons are moving, click their visible art, drag/reorder, scroll overflow, open a window preview and drop a file. Confirm the intended item receives each action; a departing icon must never launch.
- Repeat across all four dock edges, 100–300% DPI, mixed-refresh displays, and secondary docks. Check that secondary utility icons shift with app slots, the dock stays within the work area, and animated art does not intercept clicks outside the dock. Verify the launcher and notch remain responsive.
- Change profiles, animation speed, launch bounce, entrance/exit, smooth resizing, indicator motion and reduced motion. Reduced motion or gaming should still snap to the correct final state. On a four-thread PC with adaptive effects enabled, verify reduced decorative effects and native dock blur but continued hover motion; disable adaptive effects to compare. At sustained resource pressure, compare timing at the existing constrained 30 Hz budget.
- Record idle CPU/GPU/private memory, p95 frame time during 30 open/close cycles and pointer sweeps, and thread/handle counts before and after. Compare to the prior build under identical settings, refresh rate and workload. Do not infer hardware FPS gains from the arithmetic-only tests.

## Bidirectional window transitions and slim shelf
- In Floating mode, minimize a normal app with its title-bar button, dock double-click (when enabled), and dock context menu. Restore through the app icon, minimized tile, Windows taskbar, or Alt+Tab. When DWM provides a retained surface, a real composed window preview should move toward/from the actual icon and use real window bounds; it must never delay or block the native Windows action. Windows may still show its own animation.
- Repeat with multiple windows, rapid reversals, apps closing or becoming minimized during a transition, a moved/maximized window, and an icon outside the visible overflow range. No phantom overlays should be shown for stale/missing windows. Verify when the dock is auto-hidden, when switching virtual desktops, and with fullscreen games.
- Check 100%, 150%, 200%, 300% DPI, negative virtual-screen origins, and secondary displays. Confirm the independently owned overlay never steals focus or intercepts clicks. Test reduced motion, the existing animation enable switch and the dedicated minimize/restore toggle. Verify disabled feedback does not request window geometry through this feature.
- Select Slim shelf in the Appearance presets. Inspect light/dark and custom tint, opacity, all four edges, and the settings preview. Check separators, native artwork, running dots, settings/tray utilities, overflow, and pointer magnification. Existing pins and custom layout must remain intact.
- On a four-thread low-end PC, compare 30 minimize/restore cycles and pointer sweeps with the previous build. Record frame times, idle CPU/GPU, working set and GDI/USER handles. Confirm overlay updates are capped under adaptive effects and an idle transition schedules no further animation. Do not claim measured performance without running this check.

## Live compositor preview and Control Center refinement
- Minimize and restore Notepad, File Explorer, a browser and a GPU-rendered app. Verify actual app content (not a silhouette) with a stable aspect ratio. The underlying Windows action must happen normally. Rapidly reverse the same window, alternate between two windows and close a source while animating. The thumbnail must disappear at completion; it must not remain on the desktop or steal focus. Test clicking the underlying app while the preview crosses it; disabled/non-activating native popup behavior must be confirmed on Windows 10 and 11.
- DWM may not retain a current surface for every minimized or protected window. Test a protected content window, virtual desktops and suspended/cloaked windows; do not attempt to capture around Windows' protection. Registration/property failures must show no synthetic silhouette. Check the ordinary native animation remains available.
- Verify the Control Center header has its own space and the media card starts below it. Check a long song title, long Bluetooth/SSID labels, audio-output names, small and large scaling, custom light/dark colors, custom opacity and all nine blocks rearranged, hidden and re-enabled. Scroll on a short display and confirm the header remains accessible. Tab through the slider/control buttons, test the actual Windows settings and check externally changed values.
- On the target N150 system, compare 30 minimize/restore cycles with the previous patch. Record frame time, CPU, GPU, DWM resource usage and USER handles. Check that exactly one preview relationship is active during motion and none remains idle. Compare animations at 100%, 150%, 200% and 300% DPI and both monitors. Do not infer zero lag from the pure geometry tests.
- Run the targeted tests: `cargo test --locked --target x86_64-pc-windows-msvc window_flight_finishes_at_actual_icon_or_window` and `cargo test --locked --target x86_64-pc-windows-msvc hub_height_respects_layout_and_compact_rows`.

## Directional window transitions and connectivity menus
- Toggle the minimize/restore setting on. Minimize and restore a normal window in the bottom dock, then repeat for a top, left and right dock, and a second monitor. The visible strips should taper toward the real icon and reverse to the full window. Quickly reverse direction while in flight. Confirm no stale overlay, black margins, focus theft, or input interception. DWM can fall back to a single thumbnail or normal Windows behavior when cropping is unsupported.
- On a low-core device verify the lightweight profile uses at most six compositor relationships and caps the animation to roughly 30 Hz; normal hardware uses up to twelve and sustained pressure can use one. Compare CPU/GPU and frame times across repeated flights. Confirm no thumbnail relationships remain active after completion, reduced motion disables the effect, and native minimize/restore remains independent.
- In the notch and standard Control Center, click both the main Wi-Fi/Bluetooth tile and its chevron with the radio on, off and unavailable. Each click should open the relevant detail page without changing connectivity. Only the explicit toggle in that page should ask to change the actual radio state. Check connected devices/networks, refresh, Windows Settings fallback and cancellation of the confirmation. On both main and secondary displays use Back, and in the notch press Escape, to return to the same Control Center. Confirm custom notch colors and opacity persist in both detail pages.
- Run the targeted Windows regression tests: `cargo test --locked --target x86_64-pc-windows-msvc genie_strips_remain_connected_and_restore_to_full_window` and `cargo test --locked --target x86_64-pc-windows-msvc hub_radio_tiles_open_details_without_toggling_radios`.

## Build and release gate

From the Windows project root:

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --locked --all-targets --target x86_64-pc-windows-msvc
cargo test --locked --target x86_64-pc-windows-msvc
cargo run --locked --target x86_64-pc-windows-msvc
```

Run the resource regression script from the existing lifecycle checklist.
Test on actual Windows hardware before generating a public installer.


## Fluid window motion and connectivity redesign
- On a low-core PC with adaptive effects enabled, compare a sequence of 20 minimize/restore cycles using the same ordinary application and dock placement before and after this patch. Watch CPU, GPU, memory, DesktopUI window/handle counts and the frame-time distribution; verify that the preview is released after each flight and idle CPU returns to baseline. Test rapid reversal, every dock edge, maximized windows, a distant secondary monitor, and unavailable/protected thumbnails. Native Windows actions must still complete when the optional effect cannot render.
- Test both expanded Control Center implementations with 100%, 150%, 200% and 300% display scaling; switch light/dark and customize the notch colors. Verify the back button, refresh button, explicit radio switch, connected and available groups, pairing, network passwords, saved network removal, busy/unknown radio states, keyboard focus, and scrolling with long device names. No list label or main connectivity tile should toggle a radio. Verify external Windows changes and cancellation of the existing confirmation.
- Run the added regression tests: `cargo test --locked --target x86_64-pc-windows-msvc genie_fixed_canvas_and_outline_match_strip_area`, `cargo test --locked --target x86_64-pc-windows-msvc genie_deadlines_do_not_replay_missed_frames`, and `cargo test --locked --target x86_64-pc-windows-msvc connectivity_header_only_explicit_switch_changes_radio`. Also run the existing crowded network panel clipping and radio routing tests.

## Native Windows caption and restore path
- With Minimize feedback enabled and normal DesktopUI animations selected, minimize Notepad, Explorer and a browser using their **own** Windows caption minimize buttons; restore each via the native Windows taskbar in floating mode, Alt+Tab, and the dock. Repeat with maximized windows, mixed DPI/monitors, both directions on all dock edges, and rapid minimize/restore reversals. Verify actual bounds, no late repeated flight after the dock model refreshes, no focus theft, and unchanged native controls.
- Compare event-to-visible-preview latency and CPU/GPU/handle use before and after on a low-core laptop. Exercise Windows+Down, Show Desktop, rapid app switches, closing a window during motion, virtual desktops, protected/unavailable surfaces, reduced motion, gaming, battery saver and explicit low-resource mode. At most one active preview should remain; when a real surface is unavailable, Windows must complete the normal action without a synthetic placeholder.
- Run `cargo test --locked --target x86_64-pc-windows-msvc native_motion_`, `cargo test --locked --target x86_64-pc-windows-msvc genie_`, and `cargo test --locked --target x86_64-pc-windows-msvc transition_metadata_does_not_change_window_snapshot_identity`. The previous outline and pacing tests remain applicable.

## Optional native animation replacement
- Before opt-in, capture the original Windows **Animate windows when minimizing and maximizing** preference. Verify the new switch is off by default and remains off when importing a profile that enables it. Enable normal/adaptive animations and minimize feedback, then enable the new switch and confirm the session-wide scope. Wait for the Active status before testing.
- Minimize and restore with both native caption buttons and the dock, including rapid reversals. Confirm no competing Windows animation and actual native window state changes. Test a window not represented by the dock and an unavailable/protected DWM surface: the native operation must still complete, possibly without an animation. Windows-managed transitions outside the SPI preference may remain.
- Toggle replacement off, quit normally, force-end the parent process while the watcher survives, restart DesktopUI, enter safe mode, run emergency restoration, and test uninstall/upgrade. Verify the original Windows setting is restored, including when it was already disabled before opt-in. Test a stale journal after signing out and in: it must not change the new session. Test an external re-enable: DesktopUI must yield until the option is toggled again. A same-value external change while disabled cannot be distinguished; the lease restores the original preference when released.
- Verify the session setting is restored when replacement pauses for gaming, fullscreen, idle, reduced motion, remote sessions or low-resource preferences. Confirm the application does not repeatedly write the preference, and that normal UI rendering and other Windows animations are unchanged.
- On an N150 or similar low-end computer, repeat at least 20 cycles, watching frame-time distribution, CPU/GPU usage, memory and handle counts. Compare before/after, including 60 and 120 Hz displays and a 30 Hz cap. No replay of missed native frames, idle preview window, growing thumbnail count or regression in ordinary dock use.
- Run `cargo check --locked --target x86_64-pc-windows-msvc`, then `cargo test --locked --target x86_64-pc-windows-msvc genie_`, `cargo test --locked --target x86_64-pc-windows-msvc native_animation_replacement_`, `cargo test --locked --target x86_64-pc-windows-msvc animation_recovery_journal_` and `cargo test --locked --target x86_64-pc-windows-msvc imported_profile_cannot_enable_sensitive_permissions`.

## Release readiness: animated windows, overview and independent recovery

This is a source patch; Windows compilation and all manual checks below are outstanding.
Use a test account/VM for forced freezes and uninstall/rollback tests, not a machine
with unsaved work. The default is non-disruptive: native animation replacement and
automatic DesktopUI exit remain off until explicitly enabled. A user may re-enable
Windows animations in system settings; DesktopUI must relinquish its lease.

| Scenario | Expected behavior |
| --- | --- |
| Genie, Scale, Glide, Windows only | Each custom style works in both directions and on every dock edge; Windows only restores normal OS preference. Rapid reversal retains correct endpoints; a failed DWM preview releases replacement for the next action. |
| Protected or unavailable preview | No fake window content. Real Windows action still completes. The current native transition cannot be replayed after an event; subsequent actions use the user's original native preference if replacement failed. |
| Actual N150 hardware | Adaptive reduces band count on a high-resolution source or cross-display motion; sustained resource pressure uses one surface. Compare 100 minimize/restore cycles before and after; confirm memory and handle counts stabilize after idle. |
| Minimized tiles | On each monitor, hover a minimized tile with live previews enabled, click it to restore, then close from an external app. Verify no stale tile or registered thumbnail persists after dismissal. Windows may withhold minimized/protected surface content. |
| Window overview | Right-click an app with windows on multiple monitors. Choose overview and navigate through pages, restore and close selected windows. Verify each card represents the correct HWND owner, and the text picker remains usable with previews disabled. |
| Spring-loaded stacks | Enable folder stack hover, drag a file over a pinned folder for 650 ms, then into the open stack. Copies require the separate existing opt-in and retain the original. With copying off, no file is written. Close stack before delayed copy completion; it must not reopen. |
| Recents and materials | Enable Recent applications, test a packaged app and a conventional app, pin and hide them, restart. Confirm no duplicate recent entries or hidden-app tracking. Try light/dark system glass, low contrast and no-blur configurations. |
| Activity Hub | Change actual Windows volume and mute via keyboard, Settings and Control Center. Confirm a short volume display returns to playback/timer/charging. Disable Volume activity and verify it does not appear; no notification on first audio enumeration. |
| Fullscreen | Test borderless/maximized normal apps, exclusive fullscreen games, fullscreen video and a game on a secondary monitor. No passive dock popup should remain over a covering game in gaming mode. A deliberately open launcher remains under user control. Geometry and styles are heuristic; verify each actual title. |
| Compatibility | Run a recognized desktop dock alongside DesktopUI. Verify a possible-conflict notice and release of native animation replacement. No external app is modified. Detection is allowlist-based, not a comprehensive verdict. |
| Independent recovery | Opt in to repeated responsiveness recovery, then in a VM suspend/freeze DesktopUI's main process while its recovery watcher survives. Confirm the watcher stops only the verified DesktopUI parent after repeated native timeouts and no frame progress, and restores original taskbar/animation state. Recovery is best effort, does not auto-relaunch, and may lose unsaved DesktopUI preferences. |
| False positive prevention | Leave the dock hidden/idle, sleep/resume the machine, open a long confirmation dialog, and test disabled recovery. No automatic exit from inactivity, modal dialogs or delayed samples. Disable during normal use; the next pulse disarms. Force-end both parent and watcher separately; verify startup journal recovery. |
| Verified rollback | Pause automatic checks and locate a previous stable release. Retry within 30 seconds; expect cooldown. Cancel, retry verified install, test inaccessible settings storage, and ensure no downgrade starts until paused preferences can be saved. Verify backup and manual reinstall recovery. |

Use the existing CI commands:
`cargo fmt --all -- --check`, `cargo check --locked --all-targets --target x86_64-pc-windows-msvc`,
and `cargo test --locked --target x86_64-pc-windows-msvc`.
New focused tests include `motion_styles_and_adaptive_budget_keep_endpoints`,
`fullscreen_coverage_handles_negative_and_oversized_displays`,
`freeze_evidence_requires_consecutive_failed_probes`, and
`window_motion_style_and_notch_volume_round_trip`.

Use `.\scripts\Measure-DesktopUI.ps1 -Seconds 120`
from PowerShell to sample
the entire DesktopUI process group by name. Compare the same session before/after
the update; repeat during idle, animation cycles and playback. Results are CPU,
working set, private memory, process count and handle samples, not measured
animation FPS or GPU usage. Check GPU activity and frame timing separately on
Windows. A single sample cannot establish absence of memory leaks.
