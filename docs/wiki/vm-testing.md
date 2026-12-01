# Testing the macOS desktop build in a virtual machine

> **Status: Implemented (manual procedure).** Used to verify real clicks and scrolls on the macOS site view on macOS 27 ([The macOS site view](./platform-support.md#the-macos-site-view)). The guest ran macOS 27.2, not macOS 26; nothing here says how macOS 26 or earlier behaves.

A Tart macOS VM lets an agent or a contributor drive the real desktop build with real mouse and keyboard input **without using the host desktop**: no windows open on the host, no focus changes, no pointer movement. Automated tests stay the contract ([Testing](../../AGENTS.md#testing)); this is the manual on-device check, and the PR says what it did not show.

## What it is good for here

- Whether a click, scroll or drag reaches the site view, the shell and the page the way a user's does. The input arrives through the VM's VNC server, so the guest sees a pointing device, not injected events. That is what exposed the macOS 27 hit-test change.
- The debug `.app` (ad-hoc signed, frontend embedded; no installer) starting on a machine without the developer toolchain.
- Sites and pages in the real `WKWebView`: a local fixture page with capture-phase listeners that count events, plus real sites.
- Reading the accessibility tree of the shell to find buttons by name.

## What it cannot show

Pinch, two-finger swipe and momentum scrolling (no trackpad: only wheel notches, clicks, drags and a right click), GPU differences from the owner's Mac, Command-key shortcuts and Home/End over VNC, other macOS versions than the guest's, iOS and Android (a Tart guest is macOS only), signed and store builds.

## Setup

```bash
brew install cirruslabs/cli/tart                      # once
tart list                                             # reuse an existing VM; each is about 39 GB
tart clone ghcr.io/cirruslabs/macos-golden-gate-base openmedia-test-vm   # only if none exists
python3 -m venv ~/.cache/tart-vm-testing/venv && ~/.cache/tart-vm-testing/venv/bin/pip install vncdotool Pillow
```

Keep 15 GB or more free on the host. Never delete a VM or an image without the owner's say-so. Stop the VM when done (`tart stop`).

## Boot headless and drive it

```bash
tart run --no-graphics --vnc-experimental --dir=share:$HOME/openmedia-vm-share openmedia-test-vm &
# prints vnc://:PASSWORD@127.0.0.1:PORT (one-time password; keep it out of commits and PRs)
tart exec openmedia-test-vm sw_vers -productVersion   # record the guest version in the report
```

- The guest agent (`tart exec`) runs as `admin` with passwordless `sudo`.
- If the guest has no network (the host firewall can block DHCP), set a manual address: `tart exec VM sudo networksetup -setmanual Ethernet 192.168.64.51 255.255.255.0 192.168.64.1`.
- The screen is 1600x1000 points; the VNC framebuffer is 2x. Send input with [vncdotool](https://github.com/sibson/vncdotool) in points times 2.
- Find shell controls by name in the accessibility tree: a small Swift program (`swiftc`, run in the guest with `tart exec`) walks `AXUIElement` for the `openmedia` process and prints role, name and frame. The page itself is a web view; inspect it with the app's own tools or a fixture page that logs events.

The agent skill `tart-vm-testing` carries the scripts (`vm-up.sh`, `vnc.py`, `vmui.py`, `axtool.swift`) and the full list of input quirks.

## Input quirks measured on macOS 27

- Wheel buttons are inverted over VNC: if a page does not scroll, send the opposite direction before reporting a bug, then confirm the bug against the unmodified build.
- Shifted characters and capitals need Shift held. A bare key press of `_` arrives as `-`.
- Command-key chords are unreliable; use menus or the accessibility press action and say that Command shortcuts were not tested.
- A failed key combo can leave modifiers pressed: release them first in every script.
- Plain clicks reach hover-only page controls, but a pointer move gives the app no hover.

## Getting the build into the guest

1. Build the debug desktop app on the host (for example `yarn tauri build --debug`) and sign it ad hoc: `codesign --force --deep --sign - OpenMedia.app`. Never upload or publish the result ([Platforms and Pricing](../../AGENTS.md#platforms-and-pricing)).
2. Send it as a tarball: `tar -C DIR -cf - OpenMedia.app | tart exec -i VM tar -C /Users/admin -xf -`. Copying through the shared folder breaks symlinks in bundles.
3. Run the executable inside the bundle with its output in a file and read the file after each step.

## Evidence

- A click or scroll worked if the fixture page's counters, the app's log or the accessibility tree say so. Screenshots are for the report and for your eyes; [AGENTS.md](../../AGENTS.md#testing) forbids them as automated test evidence.
- List in the PR what was not verified, and which macOS version the guest ran.
