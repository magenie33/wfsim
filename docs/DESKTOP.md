# The desktop client

WFSim as a Windows and Mac app — the same `site/` the browser gets, served from a
directory the app can replace, so it updates itself and never sends anyone back
to a download link.

## Why it exists

Every simulation runs on the reader's own CPU, so the client works offline, and
it has its own profile, so presets in `localStorage` survive clearing the
browser's data.

**THE CLIENT IS THE SITE, and differs only in where it runs.** Every page,
every account feature and every number is the browser's; what the client adds
is what a browser tab cannot give — content already on disk, a profile of its
own, and computing that no browser puts to sleep. A feature only the client
has, or one only the browser has, is a debt both copies then carry.

**THE SAME ANSWER EVERYWHERE, AND A NATIVE ENGINE ONLY ON THOSE TERMS.** The
board's verification and `one_fight`'s "a moved answer is a bug" rest on one
source computing one number, and that is worth more than any speed. So the
client computes the board's rows natively — the library the release carries,
faster than the wasm — only because both are one answer:

- **by construction**: every transcendental in the engine is `rules::math`, the
  pure-Rust `libm` on every target, so neither the platform's maths library nor
  compiler-builtins decides a last bit; `check_gas` refuses a direct call;
- **by proof**: `check_gas` holds native and wasm to the same gas, work and
  score on every commit, and the page proves the library against its own wasm
  before using it (`nativeBoardReady`, `82-desktop.js`) — the rows of
  `tests/gas/rows.json`, a tenth of their runs, bit for bit. A difference, an
  error, or a library of another engine id, and the session computes on wasm.

Everything else — the simulator, the optimizer, a riven gain — runs on the wasm
in the page.

## Shape

```
desktop/                     an INDEPENDENT cargo workspace — it depends on
  build.rs                   nothing in engine/, so the main CI never compiles
  payload/                   Tauri and the shell has no reason to change when
  src/                       the engine does; `payload/` is generated content
    main.rs                  (docs/DISTRIBUTION.md)
    layout.rs
    native.rs                loads the native engine, calls it on a pool
    payload.rs
    protocol.rs
    update.rs
%LOCALAPPDATA%\WFSim\
  current\                   what the webview serves — the only directory read
  next\                      what the updater is assembling
  prev\                      the version `current` replaced; the way back
  boot.json                  consecutive launches that never rendered
  native/                    the native engine, copied out of `current/`
```

The window is a Tauri 2 webview pointed at a **custom protocol** that reads
`current/`. Not a localhost server: a server listens on a port, and a port is a
firewall prompt on every install. `protocol.rs` serves files with
`Cache-Control: no-store` — `index.html` and `app.js` keep their names across a
swap, so the webview would happily serve its own cached copy of the old one.

**The site's api reaches through the shell.** Every engine call is answered in
the page — by the wasm, or by the native library through the `engine` command —
so a request reaching `/api/` is the SITE — board,
account, sync, the extension script — and `protocol::proxy` forwards all of it
to `wfsim.app`. Without it the SPA fallback answers `/api/account` with
`index.html`, and the page says accounts are not available here. The shell, not
the webview, keeps the site's cookies (`session.rs`, `session.json` beside
`current/`): the page lives at `wfsim.localhost` and the cookies belong to
`wfsim.app`. A sign-in leaves for its provider in the window, and the
provider's redirect back to `wfsim.app` is caught by `on_navigation` and
replayed through the proxy, so the session lands in the shell.

The compute page accepts queue snapshots with optional throughput. Its API
fallback specifies `/api/board/demand?format=queue`. An unmarked WebView
request forwarded by the shell carries a browser user agent and no
`Sec-Fetch-Site`. If the snapshot lacks the complete category breakdown
or hourly rates, that request receives a non-cacheable `ok: false` response.
The category renderer then omits the demand card and keeps the device
controls available. These headers select presentation compatibility only.

On glibc Linux, the shell reserves 16 KiB of optional static thread-local
storage per thread before startup. The dynamic loader reads
`glibc.rtld.optional_static_tls` at exec. The shell re-enters the extracted
executable once before accessing the app layout. This leaves space for the
signed native library's initial-exec TLS when it loads after WebKit.
Other tunables and larger reserves are preserved. The packaged AppImage
runs the same startup path for normal launches and its self-test.


**THE NATIVE ENGINE IS CONTENT, NOT SHELL.** `wfsim-native` (`native/`, a
cdylib over `webapi::route_text`, the wasm `api`'s own door) ships in the
release as `native/wfsim_engine.<hash>.dll` beside its data pack and
`native/engine.json`, which names both, the engine id and their SHA-256s, so an
engine change reaches every client as a file swap. The shell holds it by three
C functions (`wfsim_install_data`, called once with the pack before the first
call, `wfsim_api`, `wfsim_free`) and nothing else, so it still compiles nothing
of the engine; a library without the first carries its own data.
`native.rs` loads it from a hashed copy under the data root, never from
`current/`, which every update renames and a mapped library would pin; refuses
any engine id but the one the page asks for; and runs each `engine(path, body)`
call on a pool of one thread per core, so the board's lanes compute in parallel
off the window's thread. A shell without the command fails the page's proof
and computes on wasm.

Three planes travel this way and only one of them is a release; which file
belongs to which, and why the board is not one of them, is
docs/DISTRIBUTION.md.

## Two layers, and why the frequent one is quiet

| | changes | how it ships | what the reader sees |
|---|---|---|---|
| **content** — `app.js`, `pkg/*.wasm`, `native/*.dll`, `img/` | on a code change | files, swapped by two renames | a notice, then a restart — by itself once idle |
| **live data** — the board | every hour | fetched into `live/`, beside the release | nothing |
| **shell** — the `.exe` | rarely | one file, downloaded once | a download |

Everything that moves a number is content. So the path that runs weekly is a
directory swap, and the path that means downloading 34 MB again runs almost
never. **Keeping the shell thin is the update strategy**, not tidiness.

**THE CONTENT UPDATE FETCHES ITSELF, and the reader is asked one question: when
to restart.** Whether to spend twelve megabytes on a calculator they already
have open is not a decision they have anything to decide it with, and asking it
put the update behind a button most people never pressed. So the notice appears
when there is something a click can finish. **UNANSWERED, IT RESTARTS BY ITSELF**
on the terms a browser tab reloads on: the moment a reload loses the reader
nothing (`readerWouldLose`: nothing running or being written, no field in
focus, no edit only memory holds, nobody here for two minutes) and no row is
mid-measure. A client
left computing in the tray would otherwise stay on a replaced engine, which is
handed no work; a newer engine the computing loop sees sends it looking for the
update at once instead of at the hourly check. A failure still interrupts,
unasked — a client that cannot update is frozen for good, and silence there
reads exactly like being up to date. `next/` is discarded at boot, so an update
downloaded and never restarted into is fetched again next launch.

**There is no installer**. The whole app is an
`include_bytes!` inside the executable, so the file cargo produces is the
product: double-click to run, delete to uninstall, no administrator prompt,
and in the registry only two entries in the reader's own hive — the startup
entry when asked for, and the name notifications go under (§"Notifications") —
both removed by the uninstall. An NSIS bundle was worth 9 MB of compression and a Start
menu shortcut, and cost the **bundler** — the source of both of this project's
"builds cleanly, ships the wrong thing" failures, below. Portability changes
nothing about updates: the updater's target is `%LOCALAPPDATA%`, which has
nothing to do with where the executable sits.

The page-side updater lives in `app.js` (`mountDesktopUpdater`), not in the
shell's injected script, for the same reason: an updater compiled into the shell
cannot fix its own bugs, and every reader would be frozen on the broken version.
`app.js` is the thing updates replace.

## Notifications

**THE PAGE DECIDES; THE SHELL ONLY SHOWS.** A reminder or a message the page
would say in a system notification (docs/UI.md §"Notifications") goes to the
`notify` command instead of the browser's, since the window it would come from
is minimised or in the tray, where the page still runs. The shell shows it as
Windows shows its own (`notify.rs`) and, clicked, brings the window back and
sends the page to the path it names — a path on the site and nothing else.

A portable program has no shortcut for Windows to learn its name and icon
from, so the first notification of a run writes them under
`HKCU\Software\Classes\AppUserModelId\app.wfsim.desktop`, the icon beside the
app's data; without it each notification says it came from PowerShell. The
uninstall removes the key. A shell without the command is an older one: the
page falls back to the browser's notification, which the webview may not show.

## The channel

A signed manifest lists every file with its SHA-256. The client compares it with
the manifest describing its own `current/`, fetches what differs, copies the
rest out of `current/`, and hands the finished directory to `Layout::promote`.

- **Content-addressed** — files live at `blob/<sha256>`. Each distinct file is
  stored once for ever, a release uploads only what is new, and a reader who
  skipped ten versions still downloads only what they are missing. MEASURED: a
  one-file release is **0.8 KB over the wire, 1 of 764 files**.
- **Signed, ed25519** — the bucket is public-read over a network that is
  routinely interfered with. Without a signature the channel is a way to run
  arbitrary code on every reader's machine.
- **Sources are a list, and the manifest may replace it.** Moving to another
  provider costs a manifest, not a new installer. Hard-coding one origin would
  make that origin's bad day every reader's reinstall.
- **The manifest is published last.** Until it changes no client is looking at
  the new blobs, so a half-finished upload is invisible rather than broken.

### The private key is the one unrecoverable thing

The key is kept outside the repository. Lose it and no installed client can
ever be updated again — every reader frozen, the only way out a manual
download, which is the outcome this whole design exists to avoid. **Back it up
somewhere that is not this machine.** The public half is compiled into
`update.rs`.

## Rollback

Two launches that never report a rendered page make the shell move `prev/` back
into place. `HEALTH_PROBE` polls for up to a minute rather than sampling once: a
fixed short check rolls back a good update on a slow machine.

This is the one piece of recovery that cannot live in JavaScript: it runs before
any of it does.

## Working on it

```
cargo build --manifest-path desktop/Cargo.toml     # payload is rebuilt from site/
desktop/target/debug/wfsim-desktop.exe             # run it
desktop/target/debug/wfsim-desktop.exe --selftest  # 12 assertions, exits non-zero
desktop/target/debug/wfsim-desktop.exe --reset     # forget current/ and unpack again
```

`site/` must be built first (`python scripts/build_site_app.py`); `build.rs`
refuses otherwise. **The payload is all of `site/` less what
`desktop/payload.lst` excludes**, each line with its reason: the board (live
data), Cloudflare's configuration, the pages for crawlers and agents, and the
previous build's content-addressed files. Listing exclusions rather than
inclusions is the parity: a file the site gains ships without anyone
remembering to add it, which is how the riven reader's `ocr/` and the scripts
under `lib/` were once missing from the client.

The three legal pages are not served from disk either way: the site's worker
fills sections into them (`worker/ext_documents.js`, read by `build.rs`), so the
shell asks the site for them as it does for `/api/`.

**What was packed is written once**, by `build.rs`, to
`desktop/target/payload-manifest.json`; the release script reads that back
rather than keeping a second copy.

### Checks

- `--selftest` — wasm engine, the native engine proven against it, page
  render, SPA fallback, storage, compute lanes, external links (both
  directions), IPC, the AGPL source offer, and the update channel. Run it as `dist/WFSim.exe --reset --selftest` before
  shipping. **Both flags carry their weight**: the release binary is the one
  being downloaded and is built differently from the debug one, and `--reset`
  is what makes the run about the payload just built — `Layout::open` unpacks
  on FIRST launch and never again, so on a machine that already has the app a
  selftest asserts against whatever content is already in `current/`, which on
  a developer's machine is the oldest copy anywhere. A probe that has drifted
  from the app then passes, and goes on passing until a reader with no install
  becomes the first person to run it.
- The probe spells NO content-addressed name of its own. `worker.js`, `app.js`
  and the wasm module are served under names that move every release, so a URL
  written into the probe is a second copy of a fact the build owns: it goes
  stale, the SPA fallback answers it with `index.html`, and the failure reads
  as a broken engine. Reach them the way the page does — `api()` for the
  engine, the live paths for the board.
- `python scripts/check_desktop_update.py` — publishes a baseline, changes one
  file, publishes again, and drives a real client through seeing, fetching and
  applying it, then verifies the change by reading it out of `current/`. Ends
  with the two refusals: a blob that fails its checksum and a manifest whose
  signature does not verify must both leave `current/` untouched.
- `--measure-lanes N` — what a compute lane costs in memory. MEASURED at
  **48 MB**, linear from 1 to 16, which is what removed the lane ceiling.
- `--test-open <url>` — the real browser handoff, no window involved.

## Releasing

```
python scripts/ship.py                    # the whole of it, and it verifies
python scripts/ship.py --verify           # do the channel and site/ agree now?
```

**THE CLIENT IS THE SITE — same files, same bugs — and one command is what makes
that true.** `ship.py` builds `site/`, rebuilds the payload that declares what
the client gets, publishes the channel, commits, pushes, and then fetches the
manifest it just published and hashes every file it names against `site/`. A
mirror that is only promised drifts: pushing `main` deploys `site/` on its own,
so a channel published by hand is a channel published when somebody remembers.
It refuses a tree that is dirty outside `site/`, because what ships has to be a
tree that can be checked out again.

The three steps it runs, for when one of them has to be run alone:

```
python scripts/build_site_app.py          # site/
cargo build --manifest-path desktop/Cargo.toml
python scripts/release_desktop.py         # blobs + source.zip + signed manifest
```

~2.6 s when little changed. Only a change to the SHELL needs a new download:

```
python scripts/build_desktop.py           # dist/WFSim.exe + source.zip + notes
```

~52 s, and it is plain `cargo build --release` — no bundler.

No version number is ever chosen, and none appears in the filename. Windows
needs a version field for its own bookkeeping, so `build_desktop.py` derives it
from the build date, and `build.rs` stamps that date plus the **commit** into
the binary as `WFSIM_SHELL_BUILD`. The window declares it as
`window.__WFSIM_SHELL__` before the page boots — a global rather than a command
because content has to be able to branch on it while it loads — and `/support`
prints it as the `shell` line.

**IT IS THE ONE IDENTIFIER AN UPDATE CANNOT MOVE**, which is what makes it the
one worth quoting: the release a client runs is everyone's release and changes
under it weekly, while the binary is whatever was downloaded and stays that
until somebody downloads again. A shell too old to set the global leaves it
undefined, and that absence dates it too.

**On the network drive the download is always `WFSim.exe`, and the notes carry
no date.** A share link is tied to the filename, so renaming invalidates every
link already posted. And a date would say something untrue: a file stamped
August, read in December, looks stale, when in fact any copy updates itself to
current on its first run. The SHA-256 tells two builds apart, and does it
precisely.

**THE RELEASE PAGE IS THE OPPOSITE CASE, and carries a versioned zip.** Its
whole purpose is the history the share link cannot keep, so an asset there has
to say which release it is; nothing links to it by filename. It is a zip rather
than the executable because a browser refuses or buries an unsigned `.exe`
before the reader ever reaches Windows' own notice, and this build cannot be
signed. `使用说明.txt` does not travel with it: that file says which of two
files to download and what SmartScreen will do, and a release page answers both
in its own body.

### A new shell is offered by the content

**A SHELL NEVER REPLACES ITSELF, BUT CONTENT REACHES EVERY SHELL**, so content
is what tells an old one. `SHELL_MINIMUM` (`82-desktop.js`) is the oldest
build date the content does not ask to be replaced; a shell older than it, or
too old to state `__WFSIM_SHELL__` at all, gets a notice in the corner opposite
the restart notice, linking the drive `DOWNLOADS` names, and `/download` offers
the file instead of saying there is nothing to install. Closed, the notice
stays closed until the minimum moves. **Raise it only once the new file is on
the drive**: ship it earlier and the notice sends readers to the old one.
`check_desktop_shell_notice` holds it.

### The network drive

`dist/` holds `WFSim.exe`, `source.zip` (AGPL requires the source to be offered
wherever the binary is) and `使用说明.txt`, which says which of the two to
download — **specifically that the source archive is not something a player
needs** — plus the SHA-256 and what to do about SmartScreen.

`WFSim.dmg` and `WFSim.AppImage`, from a release run with the Mac and Linux boxes
ticked (`gh run download`), go in the same folder: `DOWNLOADS` points every
button at the same share.

Upload once. It is a **download link, not an update channel** — a network drive
has no stable direct URL.

### The offer: a pointer, and a page

`/download` is the offer. It is a page of the SHELL like `/support` and
`/benchmark` — it belongs to no weapon, and it is **not a fourth module**,
because it produces nothing the builder, the simulator or the optimizer
consume.

It is a page rather than a button because what a downloader asks is a page:
what SmartScreen does on first run, why the program is unsigned, what updating
costs, what uninstalling means, where the source is. The SmartScreen section is
the **owner's own wording**, transcribed from the notes file that ships beside
the binary — the notes answer the warning after the download, and the page
answers it before.

**The topbar's settings menu is the only entry**; the home page offers no
download at all. Nothing reads the user agent outside /download, which is the
surface that hands a Mac its own download and tells a Linux, phone or tablet
reader it will not run there. An iPad's Safari says "Macintosh"; its touch
points are what tell it apart.

**Windows, Mac and Linux**, every desktop Warframe runs on, the Linux one
through Proton and the Steam Deck. The sections true of one download only — the
first launch, the uninstall — carry `data-dl-os` and show for the system asking.
All three files sit in the one network drive folder. The official clients stop
at good enough on purpose: throughput tuning is left to third-party clients
(docs/CLIENTS.md), which the official engine library exists to serve.

**The source is named beside the button.** This site does not host the
executable — it is on a Quark network drive — and a reader about to run a
downloaded binary is entitled to see whose drive it is on before they click.
The badge links to the same place, so "where does this come from" and "take me
there to look first" are one click apart. Its mark is a **generic drive glyph,
not Quark's own logo**: the badge has to say which service this is, which the
name does, and reproducing somebody else's trademark would borrow their mark
for a claim they have not made about this file.

**Inside the client**, `/download` says there is nothing here to install. The
URL is typed by hand and read off a video, so it has to answer there too.

`scripts/check_downloads.mjs` holds all of it. The NAME is what it asserts
rather than the element — an icon alone identifies nothing, which is the
failure the badge exists to prevent — and it asserts that the page ANSWERS each
question, since a page carrying the button and none of them is the button with
more scrolling. Its negative control is the other two desktops: a Mac or Linux
reader must be told, and handed no download link. It also reads the built
`site/download/index.html`, because the prerendered head is the half no browser
assertion can see.

## Three ways this builds cleanly and ships the wrong thing

All three produce a zero exit code, and none of them is visible in a log. They
are why `build_desktop.py` refuses an
executable under 20 MB and why `check_desktop_probes.mjs` exists. Two of the
three were the BUNDLER, which is no longer used — dropping the installer
dropped them with it.

**The bundler picks a binary, and picks the wrong one.** With two `[[bin]]`
targets in the crate, Tauri bundled `updatekit` — the signing tool — renamed it
to `wfsim-desktop`, and produced a 288 KB installer that installs cleanly and
runs something that is not this app. `mainBinaryName` renames the choice; it
does not make it. The fix is to have one binary: `updatekit` is an
`examples/` target, invisible to `cargo build --bins`.

**LTO deletes the payload.** The app is a 29.2 MB `include_bytes!` static, and
`lto = true` drops it as unreachable: the same source builds to 268 KB with LTO
and 33.7 MB without. Both link, both run, and the small one unpacks nothing.
LTO is off, and costs nothing here — 87% of this binary is data.

**Chrome renders a blank icon and reports success.** `--screenshot` at sizes
between about 96 and 160 px writes a well-formed, fully transparent PNG and
exits 0. `icon.ico` shipped with an empty 128 px layer — the size Windows uses
for large-icon views. `make_icons.py` now counts opaque pixels in every layer
and fails on any that is empty.

The shared shape: **a generator that does not check its own output**. Each one
was caught by an assertion about the artifact, never by the tool that made it.

## Not signed

No code-signing certificate. SmartScreen shows its blue warning on first run and
the notes file says so with the steps. A certificate would not remove the
warning immediately either — SmartScreen goes on file reputation, so a fresh
certificate still warns, just with a name attached.

The Mac app is signed **ad hoc**, which Apple Silicon requires to run anything,
and not notarised, which needs a paid Apple identity. Gatekeeper refuses the
first launch; `/download` and the release body give the way past it.

## macOS

`WFSim.dmg` holds `WFSim.app`, one **universal** binary, Apple Silicon and Intel,
so no reader picks the wrong download. Its data lives in
`~/Library/Application Support/WFSim/`, laid out as on Windows.

**THE PAYLOAD IS A FILE IN THE BUNDLE, NOT A STATIC.** Embedded, it would ship
once per slice, twice over. `build.rs` writes each slice's payload to
`desktop/target/payload-<target>.bin`; `build_desktop.py` refuses two that
differ, puts one in `Contents/Resources/payload.bin`, signs the bundle after
(the signature seals Resources) and makes the image with `hdiutil`. A release
binary never falls back to the build's own copy, so a bundle without its
payload fails its selftest rather than passing on the build machine.

The bundler makes the `.app` only: its disk-image script drives Finder, and
would have to run again after the payload goes in anyway. The release workflow
runs the selftest twice, natively and under Rosetta, because a slice nobody ran
is a download nobody has seen fail.

What differs from Windows, each where the reader expects it:

- **The Dock reopens a hidden window** (`RunEvent::Reopen`); the tray is the
  menu bar.
- **Open at login is a LaunchAgent**, `~/Library/LaunchAgents/app.wfsim.desktop.plist`,
  rewritten on every launch while on, as the Run key is. On Linux it is an XDG
  autostart file naming `$APPIMAGE`, the file the reader keeps, never the
  mount the AppImage runs from.
- **No uninstall button**: a Mac app goes to the Trash. The settings page says
  what else to remove.
- **WKWebView ignores `data_directory`**, so a selftest gets a fresh data store
  by identifier (macOS 14 and later) instead of a throwaway profile directory.
- **The native engine comes from the official engine library**
  (docs/CLIENTS.md), the one every other client reads: the release carries a
  Windows library only. `native::official` verifies the signed manifest, takes
  this machine's `<arch>-<os>` build and its data pack, and caches both by
  hash. ship.yml's `engine-mac` job builds each Mac slice on its own chip (an
  Intel runner for x86_64, not Rosetta) and holds it to the shipped wasm
  (`check_gas.mjs`) first; an engine without one computes on
  wasm. A Linux shell takes the same road.
