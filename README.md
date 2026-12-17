# WindowScout

Find a window by typing part of its title or app name. Hold both Option keys to search, then release either key to bring the selected window forward.

WindowScout is a Swift and AppKit menu bar app for macOS 13 or newer.

## Build from source

Install Xcode or the Xcode Command Line Tools, then run the following in Terminal.

```sh
git clone https://github.com/EgoOrb/WindowScout.git
cd WindowScout
./build.sh
open build
```

The build script compiles for the current Mac and signs the app locally. Rebuilding may require removing and re-adding WindowScout in Accessibility settings.

## Setup

1. Move WindowScout.app to Applications before opening it so macOS can remember the permission at its final location.
2. Quit other WindowScout copies. Open WindowScout. Choose Open Settings and enable WindowScout under System Settings → Privacy & Security → Accessibility. Use the + button to add the app if needed.
3. Look for the small window icon in the menu bar. If the menu still reports a missing permission, quit WindowScout from that menu and reopen it.

## Settings

Click the WindowScout menu bar icon and open **Settings**. Checkmarks show the current choices. Both settings are saved automatically.

- **Shortcut** — Choose both Option keys (default) or Command + Shift + Option. The latter also works on keyboards that cannot distinguish the Option keys.
- **Behavior** — Choose Spring-Loaded (default) or Toggle.

In **Spring-Loaded** mode, hold the shortcut while typing. Release any shortcut key to switch to the selected window.

In **Toggle** mode, tap the shortcut and release it. Type your search and press Return to switch. Tap the shortcut again to dismiss search without switching.

In either mode, use ↑ or ↓ to select, Tab to advance, Delete to erase and Escape to cancel.

The selected shortcut reserves combinations that use those modifiers while WindowScout runs. Quit from the menu bar to restore them. Search uses the current keyboard layout without the held modifiers. Input methods that need text composition are unsupported. Secure keyboard entry may prevent the shortcut from working.

WindowScout reads the window list of regular applications through macOS Accessibility. Some applications, other Spaces and full-screen windows may limit what can be found or raised. Releasing with a typed query during loading allows up to one more second for results.

The keyboard event tap runs locally. WindowScout does not save keystrokes, search history or window titles to disk or send them over the network.

## Tests

Run `./test.sh` for simulated keyboard input and sample windows. The tests assume the B key produces b. To check real window switching, open two documents in TextEdit, search for one by title, and release the shortcut. Repeat with Escape and confirm that the original document stays in front.
