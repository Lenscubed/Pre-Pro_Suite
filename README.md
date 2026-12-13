<p align="center">
  <img src=".github/assets/logo.png" alt="Pre-Pro Suite logo" width="128" height="128">
</p>

<h1 align="center">Pre-Pro Suite</h1>

<p align="center">
  <b>Film pre-production paperwork, linked together.</b><br>
  Tag a prop once in your script and it shows up on every breakdown sheet, list, and call sheet that needs it.
</p>

<p align="center">
  <a href="https://lenscubed.github.io/Pre-Pro_Suite/"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#working-together">Working together</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  Free and open source · Free for commercial productions too · Linux, macOS, Windows, and Chromebooks
</p>

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/home-light.webp">
  <img src=".github/assets/home-dark.webp" alt="Production Home: the paperwork in three steps, from preparing the script to shoot days">
</picture>

## Who It's For

Pre-Pro Suite is made for student films and small independent crews, including people working alone. You don't need to know industry software or terms: every page explains itself, and the app walks you through the order of work.

Bigger productions can switch on **advanced production tools** (revisions, day out of days, union time sheets, and more) without them cluttering the app for everyone else.

**The app never writes your story.** It reads, links, and formats what you wrote. Anything it suggests, like "this looks like a prop", waits for a person to accept or reject it.

## Features

### Prepare the Script

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/script-light.webp">
  <img src=".github/assets/script-dark.webp" alt="The script editor with cast, props, and effects marked in color">
</picture>

- **Write or import your script.** Final Draft (.fdx), Fountain, PDF, and Word files come in formatted as a screenplay.
- **Breakdown suggestions.** The app marks cast, props, wardrobe, vehicles, effects, and more. Review them with the keyboard or mouse; only what you accept counts.
- **Optional tagging model.** A small AI model (IBM Granite, Apache 2.0) reads each scene to catch what a word list misses. It's a one-time download and runs offline on your computer.
- **Breakdown sheets and department lists.** One sheet per scene, and one list per department, filled in from your tags.

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/breakdown-light.webp">
  <img src=".github/assets/breakdown-dark.webp" alt="A breakdown sheet for one scene, color-coded by department">
</picture>

### Plan the Shoot

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/stripboard-light.webp">
  <img src=".github/assets/stripboard-dark.webp" alt="The stripboard with scenes dragged into four shoot days">
</picture>

- **Stripboard.** Drag scenes into shoot days. Page counts, run times, and clash checks update as you go.
- **Cast, crew, and locations.** Contacts, cast numbers, addresses, parking, and the nearest hospital. Optional online lookups find addresses and hospitals for you.
- **Shot lists, storyboards, and overheads.** Plan each shot, then draw it, add a photo, or block it in a simple 3D set. Overheads show where the camera, lights, and gear go.
- **Equipment.** Everything each department brings, pulled in from the breakdown.

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/shot-list-light.webp">
  <img src=".github/assets/shot-list-dark.webp" alt="The shot list, scene by scene">
</picture>

### Shoot Days

<picture>
  <source media="(prefers-color-scheme: light)" srcset=".github/assets/call-sheet-light.webp">
  <img src=".github/assets/call-sheet-dark.webp" alt="A call sheet with times, locations, cast, and what each department needs">
</picture>

- **Call sheets** fill in from the stripboard and contacts: scenes, cast, crew, locations, sunrise and sunset, and what each department needs that day. You add the times.
- **Send them to the crew.** Each person gets their own link that opens their call sheet on a phone. With your own server, it stays readable with no signal on set.
- **Save everything as PDFs**, one at a time or all at once, or as spreadsheets for Excel, Google Sheets, and Numbers.

### Advanced Production Tools

Off by default, and switched on per production under Settings: script revisions with colored pages, watermarked PDFs, TV episodes, day out of days, rest and hours warnings, schedule versions (like a rain plan), second unit, daily production reports, union actor time sheets, equipment costs, reference images, visual effects tools, and location packets.

## Working Together

There's no account to make and no company server in the middle. Your production's paperwork lives on your own computers, and you choose how they connect:

| Way | Good for |
| --- | --- |
| **Host from this computer** | A crew in one place, on a private Wi-Fi. Crew elsewhere can join through [Tailscale](https://tailscale.com). |
| **Your production's own server** | Crews in different places and at different times. Runs in Docker on any always-on computer. |
| **Shared folder** | One person on several computers, through Dropbox, Google Drive, OneDrive, Nextcloud, or Syncthing. |

Everyone keeps a full copy and can work offline; changes merge when computers reconnect. The producer invites each person by their job, which sets what they can change. The [hosting guide](server/README.md) walks through each way.

## Install

Get the app for your system from the **[download page](https://lenscubed.github.io/Pre-Pro_Suite/)**, or pick a file from the [latest release](https://github.com/Lenscubed/Pre-Pro_Suite/releases/latest). The app updates itself.

- **Windows:** run the Setup .exe. If Windows says it protected your PC, click **More info**, then **Run anyway**.
- **Mac:** open the .dmg and drag the app to Applications. The first time, macOS blocks it; open **System Settings → Privacy & Security** and click **Open Anyway**.
- **Linux:** use the AppImage, or install the package. On Fedora:

  ```sh
  sudo dnf install ./Pre-Pro.Suite-*.x86_64.rpm
  ```

  On Ubuntu, Debian, or Mint: `sudo apt install ./Pre-Pro.Suite_*_amd64.deb`
- **Chromebook:** turn on the Linux development environment in Settings, then open the .deb file and choose **Install with Linux**.

The Windows and Mac warnings appear because the app isn't signed with a paid developer certificate. Every release is built in public by [GitHub Actions](.github/workflows/release.yml) from this repository.

## Privacy

- No accounts, no analytics, and nothing about you or your productions is sent to the people who make the app.
- The app checks GitHub once a day for updates. Turn that off with **Look for updates automatically**, in the update button's pop-up.
- Online lookups (addresses, hospitals, and US weather) are off until you turn them on. They send only the address or map position, to OpenStreetMap or the US National Weather Service.
- When you work together, your paperwork travels only between your production's own computers.

## Your Files

Each production is one ordinary folder. Copy it to back up or move the whole production.

```text
My Film/
  project.prepro.json   title, breakdown colors, list of documents
  docs/                 one file per piece of paperwork
  blobs/                pictures and PDFs
  .index/               a search index, safe to delete
  .device/              this computer's settings; never shared
```

## License

Pre-Pro Suite is free and open source under the [Apache License 2.0](LICENSE). You can use it on any production, including ones that make money, with no fees, keys, or watermarks.

Every part the app is built on allows the same: the license check below fails the build if anything doesn't. The app lists all of them under **Settings → About Pre-Pro Suite**.

The app comes as is, with no warranty. Safety and labor details it fills in, such as the nearest hospital, hour limits, and weather, are a starting point: check them before your shoot.

## Build from Source

You need Rust (stable), Node 22 or newer, and pnpm. On Linux, also the WebKitGTK and Vulkan development packages.

Fedora:

```sh
sudo dnf group install development-tools
sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel libappindicator-gtk3-devel libsoup3-devel vulkan-loader-devel glslc spirv-headers-devel cmake clang
```

Ubuntu or Debian:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libsoup-3.0-dev libvulkan-dev glslc spirv-headers
```

Then:

```sh
pnpm install
pnpm tauri dev        # run the desktop app
pnpm dev              # run the interface alone in a browser, with sample data
```

Checks, all run in CI:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm check && pnpm test
pnpm check-licenses   # fails if any dependency could block commercial productions
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for how the code is laid out and the rules every change follows.
