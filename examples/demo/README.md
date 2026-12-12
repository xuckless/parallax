# Paraphrase

A fake social app in the style of X, built on Parallax to show what one Rust codebase does on iOS, Android, the web,
macOS, Windows and Linux. Everything in it is made up: 40 people, about 90 posts with threads, photos, HDR photos, a
video and looping motion, trends, chats, a wallet, live audio rooms and an assistant. Nothing goes over the network but Labs's web page and map.

How it is built, module by module, and where each Parallax feature is used: [docs/examples-demo.md](../../docs/examples-demo.md);
which widget each screen uses: [COVERAGE.md](COVERAGE.md).

The video, switches, sliders, the birthday picker, a phone's tab bar (iOS, Android) and Labs's "The OS's own views"
cards are the OS's own views, through the [inlay plugins](../../docs/inlay.md). Where a target has none, a Parallax widget
or a poster stands there. The map on Android needs the app's own Google Maps key
([docs/inlay-media-android.md](../../docs/inlay-media-android.md)); a build without one says so on the card.

## Run it

From this directory, with [cargo-parallax](../../docs/cli.md) installed (`cargo install --path crates/cli` from the
repo root). Inside this repo, build the patched GPUI fork once first: `scripts/apply-patches.sh` from the repo root
(it also writes the fork crates; `build/` is generated, [getting-started.md](../../docs/getting-started.md)).

| Target | Command |
|---|---|
| Desktop (this machine) | `cargo parallax run` (or `cargo run -p paraphrase -- --size 1440x900`) |
| iOS simulator | `cargo parallax run ios --simulator "iPhone 17 Pro"` |
| iPhone or iPad | `cargo parallax run ios --device` (below) |
| Android (emulator or phone) | `cargo parallax run android` |
| Web | `cargo parallax run web` (served with range requests, so video plays in Safari too) |

`--release` on any of them for an optimized build. Options go after `--`: `cargo parallax run -- --place money`.

### On your iPhone or iPad (macOS, Xcode)

1. Once: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`; in Xcode → Settings → Accounts, sign in with your
   Apple account; on the device turn on Settings → Privacy & Security → Developer Mode.
2. From the repo root: `scripts/apply-patches.sh`, then `cargo install --path crates/cli`.
3. Add your team id (Membership details on developer.apple.com) to this directory's `parallax.toml`, and don't commit it:
   ```toml
   [ios]
   team = "ABCDE12345"
   ```
4. Plug the device in, unlock it, and from here: `cargo parallax run ios --device --release` (or `--device "<name>"`).
   The first time, trust the developer on the device (Settings → General → VPN & Device Management) and run again.

Or open the generated project, `target/parallax/ios/paraphrase/Runner.xcodeproj` (repo root's `target/`), in Xcode
and press Run: `cargo parallax build ios --release` writes it with the Rust binary and the assets in, and Xcode signs
with the team. After a Rust change, run `cargo parallax build ios` again. More: [getting-started-ios.md](../../docs/getting-started-ios.md).

## Launch options

The same options on every target: desktop and iOS take them as arguments, the web as the page's query
(`?appearance=light&place=explore`), Android as the Activity's string extras (`am start … --es place explore`).

| Option | Values |
|---|---|
| `--appearance` | `dark` (default), `light`, `system` |
| `--look` | `neutral` (Paraphrase's own brand), or an OS look from parallax-looks: `matter`, `liquid27`, `laptop-liquid27`, `doors11`, `donux` |
| `--size` | the desktop window, `<w>x<h>` logical pixels (default `1180x820`) |
| `--place` | where it opens: `home`, `explore`, `prism`, `spaces`, `notifications`, `messages`, `bookmarks`, `money`, `profile`, `settings`, `labs` |
| `--route` | a page pushed over it (the table below) |
| `--open` | a modal over it: `drawer` (the account drawer), `shortcuts` (the keyboard shortcuts), `pro`, `toast` (a toast with an action that stays) |
| `--autoscroll` | seconds: scrolls the shown place down steadily, then logs frame times ([docs/examples-demo-frame-rate.md](../../docs/examples-demo-frame-rate.md)) |

| `--route` | Opens |
|---|---|
| `post:N` | post N's page: its thread, the post large, the replies and the reply field |
| `profile:N`, `edit-profile` | person N's profile (0 is you); your Edit profile form |
| `compose`, `compose:1`, `compose:2` | the composer: empty, with text and a poll, with the schedule sheet open |
| `chat:N`, `search:<query>` | conversation N; a search's results (`search:#parallax`) |
| `media:P:I` | post P's item I in the media viewer, over the whole window |
| `room:N`, `spaces` | live audio room N (its 3D stage); the Spaces list |
| `ask:N`, `send`, `money`, `bookmarks` | Prism with suggestion N answered; Money's send sheet; Money; Bookmarks |
| `settings`, `settings:<page>` | Settings, or a page: `display`, `notifications`, `data`, `archive`, `accessibility`, `about` |
| `labs`, `labs:<section>` | Labs, or a section: `hackable`, `elastic`, `visual`, `inlays`, `feedback`, `inputs`, `layout`, `recipes`, `access` |

## Screenshots

`cargo parallax shot` draws it in a headless Weston at a phone's size (`[shot] size`); other sizes with
`--size`: `cargo parallax shot --size 1440x900 --out wide.png -- --appearance light --route media:5:0`
([docs/cli-shot.md](../../docs/cli-shot.md)).
