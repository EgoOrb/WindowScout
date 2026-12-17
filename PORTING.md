# Adding a desktop backend

Run `cargo test --locked` to exercise the shared engine without a desktop session. Linux currently has no GUI backend. The fallback entry point prints an unsupported-platform message.

1. Add the native dependencies under a Linux-specific target in Cargo.toml. Select the backend in src/main.rs with a compile-time condition and provide a `run()` entry point.
2. Load `Settings` from the user's configuration directory. Keep physical key codes local to the backend. Update modifier labels in `Binding::label` for the new platform.
3. Feed modifier transitions to `Keys::flags`. Set the BOTH bit only while both Alt keys are down. Feed ordinary key presses and releases to `Keys::key` with a closure translating the current keyboard layout. Consume only events flagged by the returned boolean. Dispatch the optional `Action` to the UI thread.
4. On Open, enumerate user-facing windows in stacking order. Construct `Picker<H>` from `Target<H>` values. H is a backend-owned handle. A native pointer, compositor token or test identifier can all work. Keep the original focus target for cancellation.
5. Apply edits with `Picker::edit`. Render the query, visible rows, selection and footer from `Picker::panel`. On Commit, validate the selected handle, restore it if minimized and request activation. On Cancel, discard the search. Clear keyboard state when the overlay is closed externally.
6. Use `Keys::record` for custom shortcuts. Render Preview, persist Save, and keep the previous binding if cancelled. Include a way to reset to the default.

For Linux, evaluate X11 and Wayland separately. Establish which desktop APIs provide window enumeration, activation and global shortcuts before enabling the feature. A compositor that only offers a single shortcut activation may need Toggle mode. Keep native permissions and handles outside the engine.

## Desktop test checklist

Open two windows with a unique shared title prefix. Filter to that pair, press Down and release. Check the foreground handle. Repeat after minimizing the target. Test a long query, no results, Escape, both release orders, Toggle, shortcut recording and relaunch. Also test on hardware because generated keyboard events cannot reproduce physical keyboard rollover.
