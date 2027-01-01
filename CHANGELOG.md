# A Smoother Launcher, Better Updates & Release Fixes

## Control Center connectivity and motion fixes
- Keep Wi-Fi and Bluetooth radio switches available while their device lists are scanning, and route secondary-panel actions and confirmations through the originating panel.
- Show an error when connectivity workers cannot accept forget, disconnect, pairing or refresh requests instead of silently dropping the action.
- Add a Connect action for paired Bluetooth devices that opens Windows Bluetooth settings, where Windows manages generic device connections.
- Keep motion preferences configurable when animation, reduced-motion or low-resource settings are active; align adaptive effects and battery-related frame limits with their selected settings.
- Let the Adaptive activity profile follow the active display refresh rate while preserving explicit profile limits and user frame-rate caps.
- Add regression coverage for power-saving effect limits, radio toggles during scans and the paired-device Bluetooth settings action.

## Dock reliability, window overview and activity improvements
- Added Genie, Scale, Glide and Windows-only window transitions. The two simple custom styles use one real DWM surface; Genie adapts its strip count to source dimensions, hardware constraints and cross-display travel. Failed previews release the optional native-animation lease on the existing worker instead of leaving Windows motion suppressed. The already-completed Windows action cannot be animated retroactively.
- Reuse and shrink hidden compositor destinations after flights and preview dismissal; release all thumbnail relationships and compare full native window identities during preview updates. Separate minimized-window tiles retain their app icons at rest, with real on-demand previews and restoration when available. This avoids permanently registering a live thumbnail per minimized window.
- Application window overview now opens the paged live-preview surface from the clicked dock where possible, listing the selected app's current-desktop windows, including other monitors. Falls back to a native text picker when live previews are unavailable or disabled. The normal Show all windows action remains available.
- Spring-loaded folder icons open the actual DesktopUI folder stack after a dwell, with scheduled wakeup and bounded asynchronous folder loading. Drops inside the stack use the existing explicitly enabled copy-only workflow; failed directory requests display a message and late copy results no longer reopen a dismissed panel.
- Recent applications retain exact registered package identity where available and skip hidden apps. Existing recent-history and pinned-app preferences remain opt-in. Existing adaptive glass uses the Windows compositor color and contrast-aware tint floor without sampling wallpaper pixels.
- The Activity Hub briefly displays verified Windows endpoint volume and mute changes, including external changes, before returning to existing media, charging or focus-timer content. The volume activity setting can be disabled. No extra device polling.
- A shared covering-window geometry check handles oversized borderless fullscreen surfaces, negative display coordinates and mixed monitor layouts. Gaming mode dismisses passive popups and cancels window preview motion; explicit launcher behavior remains unchanged.
- Expanded read-only compatibility observations for other dock software. Possible conflicts pause native-animation replacement; no other software is disabled or stopped. A bounded anonymous heartbeat pipe extends the existing recovery watcher with independent, opt-in freeze detection. Repeated actual native message timeouts, unchanged completion state and verified same-session executable/window ownership are required before DesktopUI itself may be stopped. No Explorer or third-party process termination. Disabling recovery, modal activity, sleep gaps and successful probes clear accumulated evidence.
- Rollback lookup shares the manual check cooldown, queues preference changes on the single settings writer and requires saved automatic-update pause before installing a verified earlier stable release. Existing verification, configuration backups and installer safeguards remain unchanged.
- Added numerical motion, fullscreen, persistence and watchdog-evidence regression cases, and a Windows performance sampling script. Windows compilation, real compositor behavior, independent recovery and measured performance are not yet verified.

## Optional native animation replacement and steadier Genie pacing
- Added an explicit, off-by-default “Replace Windows minimize and restore animation” switch. After confirmation, the existing Windows worker uses the documented session-only animation preference to avoid stacking the Windows effect with DesktopUI's preview. The preference affects all applications in the current Windows session, not only windows represented by the dock; unavailable previews may result in an instant minimize or restore.
- No registry edits, profile writes, hooks injected into other applications, elevation or new polling worker. The existing independent recovery watcher is armed before a change; a protected same-logon journal supports recovery on disable, ordinary exit, crash, restart and maintenance. Safe mode and imported layouts cannot silently enable this option. External re-enabling of the Windows effect suspends replacement rather than fighting the user.
- Reduced the lightweight taper to five compositor bands, use a display-budgeted cadence capped at 60 Hz (30 Hz under resource pressure), and keep slow-frame fallback aligned to the base interval with hysteresis instead of resetting the deadline each frame. Skip unnecessary tiny timer waits and missed frames.
- Added preference, recovery-journal and pacing regression tests. Windows build and live behavior, including native animation suppression and measured low-end PC performance, are not verified in this environment.

## Faster native Windows minimize and restore feedback
- Windows' own minimize and restore notifications now enter a bounded priority lane in the existing window watcher. The native state and HWND owner are confirmed before sending a transient animation event, without waiting for the ordinary 45–100 ms full-window debounce. This applies to supported native caption buttons, taskbar and keyboard restore actions as well as dock actions.
- Uses visible pre-minimize bounds when available and fresh restored bounds, preserves rapid reversals, deduplicates later snapshot updates, and discards stale/unavailable events. One animation is selected per burst; no new polling thread, screenshot capture, window injection or changes to native Windows controls.
- Precomputes the taper's fitted geometry once per flight and skips repeated source-rectangle calculations. A bounded timing offset compensates for delayed UI wakeups. Existing compositor, reduced-motion, gaming, battery and low-resource fallbacks remain in place.
- Added tests for real-state edge deduplication, bounded hint queues, geometry retention and timing. Windows can retain its own transitions; protected, hidden or unavailable DWM surfaces cannot be guaranteed to render a custom preview. Windows compilation and performance measurements remain to be verified.

## Fluid window motion and redesigned connectivity menus
- Reduced native window-transition overhead by keeping a bounded compositor surface steady for local minimize and restore animations, clipping it with one exact strip outline, and sending only destination changes after the initial DWM thumbnail setup.
- Improved elapsed-time pacing, skipped stale frame deadlines, relaxed the taper's spatial easing, and adjusted the adaptive lightweight cadence. Expensive native frames trigger a conservative cadence; large cross-display moves or compositor failures retain the bounded fallback path. Reduced-motion and existing gaming/safety gates remain unchanged.
- Modernized Wi-Fi and Bluetooth details to match the Control Center: rounded connection cards, clear radio switches, grouped connected/available networks and devices, refresh, status messages and Windows settings shortcuts. The actual Windows radio state remains authoritative; opening the detail menu does not toggle connectivity.
- Added regression cases for outline area, bounded animation surfaces, missed deadlines and connectivity header actions. Live Windows visuals and low-end performance still require testing.

## Directional window transitions and safe connectivity navigation
- Window minimize/restore transitions now taper toward the actual dock icon using several cropped DWM thumbnail strips of the original window. The dock-facing edge leads, the far edge follows, and restoration reverses the same path. All four dock edges and negative virtual-screen coordinates are supported by the geometry.
- The compositor work is bounded to one short-lived destination window, at most twelve thumbnail relationships on normal hardware, six in lightweight mode and one when CPU/memory pressure or other constrained-device policies apply. Duplicate frame/region updates are skipped, and a failed crop or shape operation falls back to one real preview. No additional capture, services, polling workers, dependencies, or Windows animation-policy changes.
- Clicking Wi-Fi or Bluetooth anywhere on the main tile or its detail arrow now opens the corresponding device/network page, regardless of the reported radio state. On/off switches remain deliberate actions inside the detail pages with existing Windows confirmation.
- Notch radio pages retain the hub's saved palette, opacity and viewport; Back/Escape return to the same Control Center rather than opening the main dock. The existing device workers refresh only while the relevant detail page is open, including after external radio state changes.
- Added geometry and click-routing regression cases. Actual DWM crop rendering, reverse transitions, responsiveness and connectivity behavior require Windows testing; protected or unavailable window surfaces may not animate.

## Real window previews and refined Control Center
- Replaced the abstract window-card silhouette with an aspect-preserving, Windows DWM-composited thumbnail of the actual application whenever the compositor supplies its content. The single reusable DesktopUI popup animates in both directions using confirmed window state and the visible dock anchor. Native Windows actions and animations are unchanged; if the thumbnail cannot be registered or updated, no placeholder is drawn.
- Added smooth elapsed-time travel, in-flight reversal, duplicate-frame suppression, size-only thumbnail updates and a roughly 60 Hz maximum for the thumbnail path (30 Hz on constrained devices). Real window identity and cloak state are checked before displaying content; the thumbnail is unregistered on cancellation or completion. No screen capture, readback, image files, new workers, dependencies or elevated permissions.
- Redesigned the expanded Control Center with an independently clipped header, modern rounded action buttons, lighter connectivity cards, larger media artwork, accent-filled sliders, a unified audio/output card, a slim battery bar and consistent screenshot/timer actions. Height adapts to custom tile visibility and ordering; smaller displays can scroll without covering the header. Preserves configured colors and actual Windows controls.
- Added geometry/aspect ratio and responsive panel-height regression cases. The preview depends on Windows' retained window surface; minimized/protected apps may show unavailable or stale content. Actual Windows compilation, capture-protection behavior, click-through, visual polish and measured performance still require Windows testing.

## Bidirectional window transitions and Studio slim shelf
- Added a smooth, reversible window-card animation from an application's last observed visible screen bounds toward its dock icon and from a minimized icon toward its actual restored window. Windows still owns the real minimize/restore operations and native animations; DesktopUI does not capture window pixels or move an application's windows to simulate the effect.
- Uses the existing debounced Windows event/snapshot worker and validates HWND, owner process/thread and minimized state. Normal window minimize buttons, dock actions, context menus and other Windows restore actions can trigger feedback when a matching visible dock icon and fresh bounds are available. Only one confirmed transition is animated at a time; hidden icons, rapid coalesced state changes or unavailable geometry fall back to normal Windows behavior.
- Reuses a single click-through native overlay and a bounded geometry cache. Low-core adaptive devices cap its updates at roughly 30 Hz even during other UI animations. Reduced motion, safe mode, gaming, fullscreen and explicit lightweight preferences suppress it; no screenshot, new threads, services, dependencies or Windows animation-policy changes.
- Refined Studio with a neutral translucent material, narrow highlight, fine utility divider, balanced launcher slot, and compact running dots whose size/opacity still ease with focus. Original app artwork and saved app organization are untouched. A Slim shelf appearance preset offers smaller margins, restrained corner radius and consistent icon proportions without changing pins or Windows integration.
- Added numerical transition and snapshot-equality regression cases, and Windows interaction/performance checks. Actual compilation, Windows compositor behavior and CPU/GPU measurements are not yet verified.

## Smoother Studio dock motion and rendering
- Replaced repeatedly integrated layout springs with an elapsed-time, critically damped motion model. App slots and the dock footprint grow and shrink together, hover magnification follows the pointer more directly, and interrupted transitions settle without overshooting.
- Launch and attention pulses have smooth turnarounds and settle rather than snapping when the existing Windows readiness/attention state changes. Pinned and background-running application behavior is unchanged; departing icons remain noninteractive.
- Paint, click, drop, and native hit geometry now share the animated primary icon coordinates instead of separately smoothing paint positions. Explicit reorders and overflow scrolling still ease shared positions.
- Secondary docks use the same fractional app-slot motion, rather than hiding a new icon until an entire slot fits. Per-item cached hover, launch, focus, and running-indicator values also avoid per-frame UI animation-map lookups.
- Studio hover tiles fade in and focused running dots morph into pills; focus animation no longer scales artwork independently of the clickable slot. Existing styles, animation preferences and saved dock layouts remain available.
- Adaptive effects reduce decorative shadows, reflections, directional lighting and native dock blur on four-logical-processor-or-smaller PCs; normal hover and lifecycle motion remain enabled unless the existing reduced-motion or power/gaming policies disable it. Existing resource checks continue to lower the scheduled frame budget under pressure. No new processes, polling threads or dependencies.
- Added numerical spring regression cases and a Windows interaction/performance checklist. Actual Windows build, hardware measurements and runtime validation remain required before release.

## Studio dock and personalized Activity Hub
- Reimagined the default Modern dock as Studio: a new DesktopUI launcher glyph, layered floating rim, light/dark palette, grouped utilities, a focused-app highlight and small running indicators. Apps occupy their own central group; Settings and open Calendar appear in the trailing utilities area. Secondary docks use the shared surface and arrange their existing Settings/tray shortcuts after apps. Original app artwork, launch and window state, drag ordering, overflow and existing safety recovery are retained.
- Added a hideable Settings shortcut (an open Settings window remains represented when there is room) and optional window-count badges. Studio omits icon reflections; legacy material choices and their compatible preferences remain available. Compact, Comfortable and Large size presets and a shared preview simplify appearance setup.
- Added notch content settings: choose Controls, Clock, Battery or an icon-only idle state; independently choose live music, artwork, artist/source, hover pause control, charging activity and active Focus Timer. Actual Windows widget and media data are reused.
- Customize the nine Control Center blocks with accessible earlier/later controls and per-block visibility. Adjacent compact tiles share a row on wide panels; narrow panels stack. Hidden tiles do not build their widget trees. The Layout button remains available even if all blocks are hidden. Saved duplicate/missing order entries are normalized and new blocks can be appended.
- Reused the existing resource sampler to cap dock animation scheduling and suppress extra blur, reflections, shadows and directional effects under resource pressure. No new services, workers, dependencies, network access or additional background polling.
- Added layout validation and settings round-trip regression cases. Windows compilation, rendering, scaling, app interactions and measured CPU/GPU impact still require actual Windows testing.

## Custom notch materials, motion profiles & adaptive performance
- Added separate 75–100% opacity controls for the notch and Control Center, plus Off, Automatic and Frosted native-blur modes. Colors and blur can now be customized independently; the compact notch defaults to 100% opacity and the panel to 92%. Windows controls Acrylic's blur radius, and unsupported or constrained configurations fall back to tint/transparency.
- Added Glide, Spring, Gentle and Crisp animation profiles alongside Adaptive, Smooth, Fast, Lightweight and Off. Width changes, panel reveals and song fades share bounded elapsed-time curves and preserve the current transition when preferences change. The spring has no overshoot.
- Reorganized the Control Center with rounded, outlined connectivity tiles, grouped display/audio controls, an expanded media card, more readable slider headings, a compact accessible close button and a battery level bar based on real Windows data. Existing system-control workers and Settings fallbacks remain in use.
- A single demand-driven EcoQoS background worker now samples Windows CPU load, memory pressure, accessibility motion and remote-session state outside the render thread. Duplicate requests are coalesced; the renderer reads an atomic snapshot. No additional executable, service, installation permission or network traffic.
- Sustained high CPU use and constrained devices select lighter animation effects across profiles. Native blur is deferred until the surface settles and disabled during gaming, power saving or resource pressure. Low-end animations retain their existing 30 Hz geometry budget; final positions remain exact.
- Native opacity changes are limited to verified DesktopUI-owned windows, and optional backdrop windows are disposed of on display removal, emergency restoration, fullscreen suppression and shutdown.
- Added material persistence, bounded animation curves and CPU-pressure hysteresis regression cases. Windows compilation, actual compositor support and measured performance remain to be verified on Windows.

## Personalized notch colors and smoother track transitions
- Added individual sRGB color pickers for the notch background and accent and the expanded Control Center background, tiles and accent. Users can link the two backgrounds, preview the palette and reset colors independently of size and motion.
- Text and indicators adapt to the chosen surface for readability. Pure black is rendered almost black so the compact native window's transparency key cannot erase the notch. Custom Control Center palettes are opaque to keep the selected colors consistent; the default palette still supports optional native glass.
- While music is playing, song changes crossfade and gently slide the paired artwork and track labels in the compact notch and its expanded media card. Rapid skips retain only the dominant outgoing snapshot; a late thumbnail updates the matching current song without restarting the width or text transition. Existing playback controls still use the real Windows media session.
- Lightweight mode draws one song layer at a time instead of blending both, and respects the existing geometry frame budget, reduced-motion and Off preferences.
- Smoothed the expansion and collapse curve, blended independent background colors during the morph, cached the fixed popup placement briefly and reused the settled glass geometry while preserving native z-order checks. No new polling threads, image downloads or system permissions.
- Added palette persistence and contrast regression cases, as well as rapid-track transition tests. Windows compilation, real media-player integration, rendering and resource measurements remain to be verified.

## Customizable notch, smoother activity and lighter Control Center
- Added notch size and motion settings under Desktop & Dock > TopBar: idle width (128–280 pt), height (30–64 pt), music expansion (0–168 additional pt), hover expansion, five animation profiles and adjustable animation speed (50–180%).
- Adaptive, Smooth, Fast, Lightweight and Off use one shared geometry model. Existing 196 × 38 pt idle and 344 pt music defaults are preserved; the settings preview, notch and Control Center use the same validated dimensions and saved preferences.
- Compact and expanded activity surfaces honor per-monitor DPI, preserve the fullscreen exclusion and continue above ordinary app windows even when the status groups are desktop-only.
- Added a session-specific pause control on hover when the playing Windows media session supports playback controls and sufficient space is available.
- Adaptive mode uses existing memory-pressure and power-policy information plus a cached processor-count check. Lightweight mode caps animated shape updates at 30 Hz, draws one media layer at a time, delays expensive control layout during the reveal and omits native glass.
- Cached unchanged media metadata and native placement/foreground queries; final animation frames remain exact. Hidden fullscreen notch viewports stop rendering. Settings and animation changes do not add a background thread, service or new Windows permissions.
- Validated popup handle ownership before registering click-away events, ignored invalid hook data and stale handles, and prevented Control Center controls from receiving clicks until the reveal is nearly complete.
- Added settings round-trip, size-bound, motion speed and sampling regression cases and expanded the Windows validation checklist. Actual build and hardware performance still need to be verified on Windows.

## Dedicated DesktopUI notch and integrated Control Center
- Replaced the shallow center status item with a separate 54-DIP-tall, near-black, flush-top notch. It has its own tapered shoulders, rounded lower corners, and shape-matched input region independently of the native or compatibility status renderer.
- Keeps a protected center gap on narrow/high-DPI displays. Normal maximized windows no longer match the notch's fullscreen exclusion merely because they fill the display.
- Clicking the notch grows the same silhouette from its top edge into the dark Control Center, rather than opening a detached window underneath. The compact surface is hidden while the expanded surface owns the region.
- Reorganized the Control Center around actual media artwork and playback controls, compact Wi-Fi/Bluetooth tiles, Windows Settings links for Do Not Disturb/Night light, real brightness/volume controls, battery and screenshot shortcuts.
- Uses fixed viewport envelopes, independent animation scheduling, cached native regions, and the existing bounded media worker. The optional DWM backdrop now follows the same silhouette after the reveal settles. No new startup or taskbar replacement behavior.
- Added notch shape and dense-status geometry tests plus an updated Windows validation checklist. Build, runtime visibility, and hardware resource measurements still require Windows testing.

## Live Now Playing in the Activity Hub
- Automatically expands the centered Activity Hub when a Windows media session starts playing; the real track title, artist and published album thumbnail appear without hovering.
- Smooth 280 ms width transitions use an independent, time-based animation. Pausing or stopping returns to the idle, charging or timer state. The hub retains its bounded centered footprint and respects reduced-motion and resource-saving settings.
- Prioritizes a genuinely playing Windows media session over a paused selected session. Real metadata is published before asynchronous thumbnail decoding, with source-and-track keyed caching and a neutral music icon when no artwork is available.
- Limits media updates and texture uploads per UI frame, backs off artwork retries and reuses the native activity brush. The existing dock layout and window interaction paths are unchanged.
- Added transition and artwork-cache regression test cases; Windows build and runtime verification are still required before release.

## Interactive Activity Hub and Windows Control Center
- Reworked the center of TopBar as a compact, flush-top DesktopUI activity surface. Its width animates for hover, live music, charging and an active Focus Timer.
- Clicking the activity surface or the Control Center status button opens the centered Control Center. A spring reveals or collapses a bounded window region; Escape, the close button and outside clicks dismiss it.
- Added real Wi-Fi and Bluetooth state/actions, hardware-reported brightness, endpoint volume/mute, current audio output, media transport and artwork, battery status, Windows screenshots and Settings links.
- Night light, Windows Do Not Disturb and output selection open Windows Settings instead of presenting unverified direct switches. Unsupported or non-selected monitor brightness uses Display Settings.
- Audio and brightness values follow confirmed worker readbacks rather than optimistic writes. External DDC/CI behavior still depends on monitor hardware and firmware.
- The Activity Hub is hidden over detected fullscreen windows; native and compatibility rendering paths use constrained hit regions and retain the existing transparency, reduced motion, low-resource and monitor scaling logic.
- Windowless GUI processes are checked through existing synchronization handles between normal window enumerations. Launch bounce continues until a matching window is observed, an explicit error occurs, or the bounded 45-second readiness wait expires with a notice.
- Group close requests require confirmation for multiple windows, preserve app save prompts, and refresh the model. Minimize uses native window identity; foreground activation respects Windows policy rather than using the unsupported SwitchToThisWindow workaround.
- Added geometry test cases and a staged Windows test checklist. Windows runtime verification is pending; the existing Windows 11 installation floor is unchanged.


## Dock lifecycle, Activity Hub & performance
- Launch feedback follows observed matching Windows application windows, with a bounded timeout and cancellation on reported launch errors.
- Normal dock clicks focus the app's known windows and restore one when all are minimized instead of opening a duplicate or showing a picker by default.
- Running indicators now also retain previously observed GUI applications while their verified original process remains alive, even after their last window closes.
- Registered app pins can match their exact Windows application identity.
- Added explicit show-all, graceful quit (close requests), and reversible hide (minimize) actions; Alt-click context menus provide a Windows Task Manager route for forced termination decisions.
- Separate minimized-window tiles are on by default for new profiles. Double-click minimization is opt-in on new profiles; existing saved preferences are preserved.
- Added a centered DesktopUI Activity Hub: actual Windows media information appears on hover when music is playing, with focus timer/idle state otherwise. Removed standalone TopBar media controls and opaque side capsules.
- Aligned native TopBar timer/activity action validation with the Rust renderer and kept hover content within a stable composition extent.
- Added an expiring, bounded local app catalogue cache; built-in and cached apps can appear before the refreshed Windows catalogue completes.
- Added EcoQoS to background compatibility scanning, protected live background app textures during cache trimming, and included Shell pipe writes in worker timeouts.
- Isolated explicit application launches in a separate reusable helper with a ten-second timeout and recovery on the next request; no automatic repeat or termination of user applications.
- Added application identity, catalogue safety and centered activity layout test cases, plus a Windows resource regression screening script and lifecycle validation plan.

## Desktop experience refresh
- Refined floating dock styling, running-app dots, and smoother launch feedback.
- Single-click focuses or restores an application; explicit double-click minimization remains available.
- Application launches from the dock and launcher use a bounded background Windows Shell worker.
- Opening an app parks the fullscreen launcher and restores the dock. Reopening resumes the previous query, page and folder.
- Improved application discovery across AppsFolder, Start Menu, desktop shortcuts, registered App Paths, running applications and explicitly pinned apps.
- Recognized maintenance applications and uninstallers are hidden by default; app visibility remains configurable.
- Reworked the launcher search field and the separate Universal Search window, with real installed app icons.
- Refined TopBar status groups, weekday/date display, and the central media activity surface.
- Added an optional local Focus Timer in the TopBar activity surface and Widgets settings. Countdown updates once per second while running; completion respects quiet notification preferences.
- Hardened launch target validation, shortcut argument handling and wallpaper image decoding.

## New application launcher
- A fullscreen, desktop-style launcher with a blurred wallpaper background.
- Finds your installed apps automatically, with their icons and names.
- Organize apps with drag and drop and folders. Your layout is saved between sessions.
- Search, page dots, mouse wheel and touchpad navigation.
- A redesigned power menu and a dedicated close button.
- Remembers the launcher session when you open an app.

## Arrange apps your way
- Drag icons between pages. Hold an icon over a page arrow to turn the page.
- Drop onto an empty spot to move an icon there, including a new page at the end.
- Drop onto an icon on another page to swap the two.
- Empty spots are saved as part of your layout.

## Smoother and more responsive
- Quicker opening animation, with icons rising into place.
- Pages now slide instead of jumping.
- Icons on neighboring pages load ahead of time.
- Faster hover response and easier scrolling between pages.
- The dock keeps magnifying and animating while the launcher is open.

## Real site logos in the media player
- Videos from YouTube, Netflix, Twitch and other supported sites now show the site's own logo.
- Music keeps its album cover. The site's logo appears when a track has no cover.
- Logos are downloaded from the sites themselves, then saved on your PC for about 30 days.
- If a logo can't be downloaded, the browser's icon is shown instead.
- See the updated Privacy Policy for what a site can see when its logo is downloaded.

## Redesigned installer
- Modernized the offline and online installer interfaces.
- Replaced the generic installer logo with the official DesktopUI icon.
- Added consistent DesktopUI branding throughout the installer.
- Improved typography, spacing, buttons and content panels.
- Added light and dark theme styling.
- Improved installation progress, completion and error screens.
- Automatically detects existing installations and displays an Update DesktopUI button when appropriate.
- Preserved existing installation security and verification checks.

## Fixes
- Fixed a Windows title bar appearing over DesktopUI when another window took focus.
- Fixed Settings, welcome and "What's New" windows not staying open alongside the launcher.
- Made the power menu readable with a solid background and black text.
- Made the page arrows easier to see.
- Adjusted the launcher window size to address it disappearing while Snipping Tool is open (not yet confirmed).

## Software updates
- Automatic update checks every three minutes.
- A lightweight update manifest (`updates.json`) reduces reliance on the GitHub API, with the API as a fallback.
- Better rate-limit handling, including retry scheduling and cooldowns that survive restarts.
- Added a 30-second cooldown between manual update checks.
- Attempting to check again during the cooldown displays an error explaining why and how long to wait.
- Improved release metadata refreshes to prevent outdated update information.
- Addressed an issue where the latest update would not be detected until rolling back to an older version.
- Automatic checks continue even when an earlier update is already available.
- Improved detection of newly published releases.
- Reduced unnecessary GitHub API requests without increasing the automatic update interval.
- Stable and preview channels, automatic downloads and verified installation are unchanged.

## Release process
- Introduced a new, faster release system.
- Improved Rust compilation through Thin LTO and parallel code generation.
- Improved build caching and portable ZIP compression.
- Reduced redundant compilation and dependency resolution.
- Added release execution timing.
- GitHub Actions now generates and publishes update metadata with each release.
- Corrected repository references to `DesktopUI-Team/DesktopUI`.
- Fixed portable ZIP and executable filename checks.
- More consistent asset names, so permanent download links are more reliable.
- Preserved regression testing, checksum verification and package security checks.

### New release commands
- `.\update.ps1 full release` — Complete local testing, packaging, verification and publication.
- `.\update.ps1 patch -Fast release` — Faster publishing for everyday updates, with GitHub Actions handling compilation and verification.
- `.\update.ps1 patch -Local release` — Builds and verifies release packages locally without publishing.

---

## Known limitations
- The launcher may still disappear while Snipping Tool is open.
- Window previews don't appear from the dock while the launcher is open.
- After saving a layout with empty spots, older versions may not be able to read your settings. Back them up before downgrading.
- Older CleanDock and OneUI installations may need a manual upgrade.
- Preview update checks and rollback lookups still use the GitHub API and its rate limits.
- GitHub-imposed rate limits may require waiting longer than the standard 30-second manual update cooldown.
- Manifest-based update checks need a published release that includes `updates.json`.