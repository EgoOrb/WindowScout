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

- **Shortcut** — Both Option keys are the default. Choose **Record Custom Shortcut…**, press the combination, and click **Save**. Escape cancels recording. You can switch back to **Both Option Keys** without losing your custom shortcut.
- **Behavior** — Choose Spring-Loaded (default) or Toggle.

The recorder accepts one key with optional modifiers, or two or more different modifiers together (Control, Option, Shift, Command). Try Control + Option + Space. Pick a combination that macOS and your apps do not already use. A single unmodified key will be reserved globally. Custom shortcuts follow physical key positions.

In **Spring-Loaded** mode, hold the shortcut while typing. Release any shortcut key to switch to the selected window.

In **Toggle** mode, tap the shortcut and release it. Type your search and press Return to switch. Tap the shortcut again to dismiss search without switching.

In either mode, use ↑ or ↓ to select, Tab to advance, Delete to erase and Escape to cancel.

WindowScout intercepts the selected shortcut while running. Quit from the menu bar to restore them. Search uses the current keyboard layout without the held modifiers. Input methods that need text composition are unsupported. Secure keyboard entry may prevent the shortcut from working.

WindowScout reads the window list of regular applications through macOS Accessibility. Some applications, other Spaces and full-screen windows may limit what can be found or raised. Releasing with a typed query during loading allows up to one more second for results.

The keyboard event tap runs locally. WindowScout stores your chosen shortcut and behavior locally. It does not save search text or window titles to disk or send them over the network.

## Tests

Run `./test.sh` for simulated keyboard input and sample windows. The tests assume the B key produces b. To check real window switching, open two documents in TextEdit, search for one by title, and release the shortcut. Repeat with Escape and confirm that the original document stays in front.
