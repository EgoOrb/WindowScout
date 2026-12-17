# WindowScout

Find an open window by typing part of an app name or title. WindowScout lives in the Mac menu bar or Windows system tray.

| Platform | Default shortcut | Native interface |
| --- | --- | --- |
| macOS 13+ | Hold left and right Option | [AppKit via objc2-app-kit](https://docs.rs/objc2-app-kit/) |
| Windows x64 | Hold left and right Alt | [WinUI 3 via windows-reactor](https://docs.rs/windows-reactor/) |

## Switch windows

Hold the shortcut, type a few letters, then release either key to bring the highlighted window forward. Search ignores case and accents. It accepts multiple words in any order and matches abbreviations such as `ffx` for Firefox.

Use ↑ and ↓ or Tab to change the selection, Backspace to edit, and Escape to cancel. Minimized windows can be restored.

Open **Settings** from the Mac menu bar or right-click the Windows tray icon.

- **Spring-Loaded** switches on release.
- **Toggle** keeps search open after you let go. Press Return to switch, or tap the shortcut again to dismiss.
- **Record Custom Shortcut** accepts a key with optional modifiers or a combination of at least two different modifiers. Release the combination, then press Return to save or Escape to cancel. Choose an unused shortcut. A bare letter will be reserved in every app.

If your keyboard misses letters with both Alt or Option keys held, try Toggle or record another combination. Some keyboards and remapping tools handle simultaneous keys differently. Secure input, protected windows, full-screen applications and other desktops can limit access. Composing text through an IME is unsupported.

## Build

Use Rust 1.95 or later. Run `cargo test --locked` for the shared tests. Quit earlier copies before launching a new build.

### macOS

Install the Xcode Command Line Tools and run the following from the repository root.

```sh
./build-mac.sh
open dist
```

Move WindowScout.app to Applications. Open it and allow it under System Settings → Privacy & Security → Accessibility. Local builds are ad hoc signed. A rebuild may require removing and re-adding the permission. Rust uses its own bundle identifier and starts with fresh preferences. The [original Swift implementation](https://github.com/EgoOrb/WindowScout/tree/swift) is preserved separately.

### Windows

Use the x64 MSVC Rust toolchain and Visual Studio C++ Build Tools with the Windows SDK. Run `build-windows.cmd` in a developer command prompt. The first portable build uses [windows-reactor-setup](https://docs.rs/windows-reactor-setup/) to download the matching Windows App Runtime. Keep the whole `dist\WindowScout` directory together, including WindowScout.ico and the DLLs. Launch `windowscout.exe`.

For development with the required Windows App Runtime already installed, build with `cargo build --locked` and copy WindowScout.ico next to the executable before running it. Reactor is a preview API. Cargo.lock pins the tested dependency versions.

## Privacy

The keyboard listener recognizes the global shortcut and translates keys locally during search or shortcut recording. WindowScout saves only the behavior and shortcut settings. It does not send window titles or queries over the network.

## Architecture

Both builds use one Cargo package. [The shared engine](src/engine.rs) handles shortcuts, preferences, matching, selection and the view model. The [Mac](src/mac.rs) and [Windows](src/windows.rs) modules own native window handles, keyboard translation, focus and presentation. See [Adding a desktop backend](PORTING.md) for the future Linux port.
