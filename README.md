<div align="center">

<img src="app/icons/128x128@2x.png" alt="Hindsight" width="96" height="96">

# Hindsight

**Instant replay for Windows. Press a key, keep the last minute.**

Hindsight records your screen into a replay buffer on the GPU, all the time, and saves it as an MP4 the moment you press the hotkey.<br>
No account, no automatic uploads, no overlay injected into your games.

<br>

[![Status](https://img.shields.io/badge/status-1.2.0-E5484D?style=flat-square&labelColor=18191D)](#status)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%C2%B7%2011-E5484D?style=flat-square&labelColor=18191D)](#requirements)
[![Encoders](https://img.shields.io/badge/encoders-NVENC%20%C2%B7%20AMF%20%C2%B7%20Media%20Foundation-E5484D?style=flat-square&labelColor=18191D)](#how-it-works)
[![Codecs](https://img.shields.io/badge/codecs-AV1%20%C2%B7%20HEVC%20%C2%B7%20H.264-E5484D?style=flat-square&labelColor=18191D)](#how-it-works)
[![Telemetry](https://img.shields.io/badge/telemetry-none-E5484D?style=flat-square&labelColor=18191D)](#your-data)
[![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial-E5484D?style=flat-square&labelColor=18191D)](#license)

<br>

**[Website](https://hindsighthq.app)** &nbsp;·&nbsp; **[Features](#features)** &nbsp;·&nbsp; **[Install](#install)** &nbsp;·&nbsp; **[How it works](#how-it-works)** &nbsp;·&nbsp; **[Performance](#performance)** &nbsp;·&nbsp; **[Building](#building-from-source)** &nbsp;·&nbsp; **[FAQ](#faq)**

<br>

<img src="docs/img/library.webp" alt="The Hindsight library: clips grouped by day, with the recorder status in the sidebar" width="880">

<sub>The library, grouped by day. The sidebar shows what the recorder is doing right now.<br>Screenshots show the real app. The demo clips are made from screenshots on the games' Steam store pages; the games and their trademarks belong to their owners.</sub>

</div>

<br>

## What is Hindsight?

Clipping tools tend to grow accounts, feeds, cloud uploads and an Electron window that sits next to your game. Hindsight does one thing: it keeps the last few seconds or minutes of your screen and saves them when you ask.

- **Always on, nearly free.** Frames go from the screen to the GPU's video encoder without ever being copied to the CPU. The recorder process doesn't load a browser engine.
- **Instant saves.** The popup confirms the moment you press the key. The clip is cut from what is already encoded and written in one pass, with no re-encode.
- **Your files.** Clips are plain MP4s in `Videos\Hindsight`. They only leave your PC when you press Share.

<br>

## Features

### Replay buffer and hotkey

<table>
<tr>
<td width="60%" valign="top">

<img src="docs/img/popup.webp" alt="The Clip saved popup sliding out of the right edge of the screen" width="100%">

</td>
<td width="40%" valign="top">

- **Hotkey anywhere**: a key, a combo or a mouse side button. It works in fullscreen games and never takes the key away from the game.
- **Confirmation without injection**: a short chime and a small card that slides out of the screen edge. The card is hidden from capture, so it never ends up in a later clip.
- **Up to 240 fps** at native resolution, or downscaled to 1440p, 1080p or 720p.
- **Clip length** from 15 seconds to 20 minutes, kept in memory. The main encoded buffer is capped at 4 GB; at high bitrates the available duration can be shorter.
- **Audio sources**: everything on an output device, or only the apps you pick (the game without Discord or music), plus a microphone. Choose the devices, and keep each source on its own track next to the mix.
- **Manual recording**: start or stop in the library, tray or configurable hotkey. Encoded video and audio stream directly to disk; replay is suspended and resumes in its previous state when recording stops. Finished recordings appear in your library. Stop before changing capture settings or installing updates. The temporary `.mp4.partial` file is only renamed after finalization; an interrupted recording is not guaranteed recoverable.
- **Quick save and pause keys**: a second key that saves a shorter clip, and one that pauses or resumes recording.
- **Auto clips** for Counter-Strike 2, Dota 2 and League of Legends, from each game's official event feed. Kills close together become one clip ("Double kill"), wins too, and deaths if you want them. They're saved silently, with no sound or popup in the middle of a game.
- **Tray popout**: click the tray icon for status, save, pause and the settings you change most.

</td>
</tr>
</table>

### Player and editing

<table>
<tr>
<td width="40%" valign="top">

- **Instant scrubbing**: each clip carries a small all-keyframe preview, so dragging the timeline shows every frame as you move.
- **Trim** with handles or `I` / `O`. A trimmed copy saves instantly by cutting on keyframes, or frame-accurately with a GPU re-encode.
- **Export presets** for where it's going: Discord (20 MB), Nitro Basic (50 MB), Nitro (1 GB), WhatsApp, email, X, or any size. The export picks the resolution and frame rate the size can carry, and AV1 is one click away when the other side can play it. Exports go to an `Exports` subfolder, so they stay out of your library.
- **Share links.** Press Share and Hindsight uploads the selection as 1080p60 and copies a link that plays right inside Discord, with reactions and a report button. Links last 14 days, and you can remove one sooner.
- **Vertical export** crops the middle of the frame to 9:16 for TikTok, Shorts and Reels.
- **Join clips** into one montage, in the order you pick them.
- **Favourites**, and an optional **storage limit** that sends the oldest clips to the Recycle Bin. Favourites are never removed.
- **Copy to clipboard.** Paste a clip straight into Discord or anywhere else that takes files. Pick the preset it's encoded with in Settings, or copy the original.
- **Library**: grouped by day, filtered by game, hover a thumbnail to skim it.

</td>
<td width="60%" valign="top">

<img src="docs/img/player.webp" alt="The player with a trimmed selection and the filmstrip timeline" width="100%">

</td>
</tr>
</table>

### Settings

<table>
<tr>
<td width="60%" valign="top">

<img src="docs/img/settings.webp" alt="Settings: display, resolution, frame rate, quality and codec" width="100%">

</td>
<td width="40%" valign="top">

- **Encoder picked for you**: AV1, then HEVC, then H.264, on NVIDIA (NVENC), AMD (AMF) or Intel (Media Foundation). If one fails, the next takes over.
- **Quality presets** that map to constant-quality encoding with a bitrate cap, so fast motion can't blow up the buffer.
- **Changes apply immediately**; recording restarts in about a tenth of a second.
- **Start with Windows** quietly in the tray.

</td>
</tr>
</table>

### Your data

No account and no telemetry. Clips, settings and logs stay on your PC: settings, logs and caches in `%LOCALAPPDATA%\app.hindsight.clips`, clips in the folder you choose.

Hindsight goes online for these things:

- **Update checks.** A few times a day it asks `api.hindsighthq.app` for the latest version. Nothing is installed without your click, updates are signature-checked, and you can turn the check off in Settings.
- **Sharing.** Only when you press Share. The clip, its title and game are uploaded to `clips.hindsighthq.app`, where anyone with the link can watch it. Links last 14 days, and you can remove one sooner.
- **Problem reports.** Only when you open *Report a problem* and press Send. It sends your description, system details (Windows, CPU, RAM, GPUs and drivers, displays, audio devices), settings and logs. You can read all of it before sending. Your user name, clip names and clip paths are removed, and IP addresses aren't stored.

<br>

## What Hindsight won't do

- **Inject into games.** No hooks, no DLLs, no in-game overlay. That keeps it safe with anti-cheat (Vanguard, Easy Anti-Cheat, BattlEye) and is why the popup can't appear over exclusive-fullscreen games (the chime still plays).
- **Upload clips without asking.** Your media is uploaded only when you explicitly press Share.
- **Run a browser next to your game.** The library window is a separate process that exits completely when you close it.

<br>

## Install

> [!NOTE]
> Download `Hindsight_1.2.0_x64-setup.exe` from [Releases](https://github.com/TheOriUHD/hindsight/releases/latest). It installs per user, no admin needed. **The installer is not code-signed**, so SmartScreen shows "unknown publisher" (More info › Run anyway).

Hindsight starts in the tray and opens its window. Press **F8** in a game to save a clip. Closing the window leaves recording running; **Quit Hindsight** in the tray menu stops it.

### Requirements

- Windows 10 2004 or later, or Windows 11.
- A GPU with a hardware video encoder: NVIDIA GTX 10-series or newer, AMD RX 400 or newer, or Intel graphics with Quick Sync. AV1 needs RTX 40, RX 7000 or Arc.
- WebView2 for the library window (part of Windows 11; the installer fetches it on Windows 10 if missing).

<br>

## How it works

```
Screen ─▶ Desktop Duplication (D3D11 texture)
       ─▶ GPU video processor: BGRA → NV12, scale          ← never leaves the GPU
       ─▶ NVENC / AMF / Media Foundation encoder
       ─▶ compressed packets in a RAM ring buffer           ← a few hundred MB at most
hotkey ─▶ cut at the nearest keyframe, remux to MP4         ← no re-encode
```

- **Constant frame rate.** Capture only delivers frames when the screen changes; an encoder thread fills gaps by repeating the last frame, so clips are true 60/120/240 fps files that editors and Discord handle.
- **One clock.** Video timestamps, WASAPI audio positions and the hotkey press all use the same QPC clock, and audio is padded with silence across gaps, so sound stays in sync for the whole buffer.
- **Two processes, one exe.** `hindsight.exe` is the recorder and tray icon. `hindsight.exe --ui` is the library window, started on demand, talking to the recorder over a local named pipe.

| Crate | Does |
|---|---|
| [`crates/capture`](crates/capture) | Windows Graphics Capture and DXGI Desktop Duplication, adapter selection |
| [`crates/encode`](crates/encode) | GPU colour conversion, hardware video encode, AAC, MP4 muxing (FFmpeg) |
| [`crates/recorder`](crates/recorder) | Pipeline, audio capture and mixing, replay buffer, hotkeys, popup |
| [`app`](app) | Tauri tray app, IPC, library, trim and export |
| [`ui`](ui) | The library window: plain HTML, CSS and JavaScript |

<br>

## Performance

Measured on a Ryzen 9 9950X3D2 with an RTX 5090, recording a 3840×2160 display:

| | |
|---|---|
| Recorder CPU at 4K60 | about 4.5% of one core |
| 4K at 240 fps | 0 dropped frames (encoder preset scales with pixel rate) |
| Popup after the key press | instant |
| Writing a 30 s 4K240 clip (111 MB) | about 0.35 s, including 0.3 s of deliberate wait for trailing audio |
| Trimmed copy, keyframe cut | about 0.1 s |
| Scrubbing a frame | about 2 ms |
| Memory | the replay buffer (Settings shows the maximum) plus about 0.5 GB the NVIDIA driver reserves for a 4K encoder session |

Game frame-rate impact has not been benchmarked across titles yet. If you measure it with PresentMon or CapFrameX, an issue with the numbers is very welcome.

<br>

## Building from source

Needs Rust (stable, MSVC toolchain), Node.js, and the Visual Studio Build Tools.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1   # FFmpeg 8.1 LGPL build + libclang into vendor\
npm install
npx tauri build                                              # target\release\bundle\nsis\Hindsight_*-setup.exe
```

Official builds are signed for the updater by `scripts\release.ps1`, which needs the private key. Plain `npx tauri build` fails at the signing step without it; set `bundle.createUpdaterArtifacts` to `false` in `app/tauri.conf.json` for your own builds.

`cargo build --release -p hindsight` builds just the exe; the FFmpeg DLLs are copied next to it.

<br>

## Status

Version 1.2.0 is in daily use on NVIDIA hardware; AMD and Intel paths are implemented but have seen far less testing. Known gaps:

- Windows Graphics Capture, an option in Settings, can hide the mouse cursor in OpenGL and Vulkan fullscreen games. Desktop Duplication, the default, doesn't.
- HDR displays are recorded as SDR without tone mapping.
- Intel GPUs use Media Foundation rather than Quick Sync directly.
- Instant replay still lives in RAM; manual recordings go to disk separately. Manual recordings do not have an all-keyframe scrub proxy.

<br>

## FAQ

**Will this get me banned?**
Hindsight captures the screen through the same Windows APIs as OBS's Display Capture and the Snipping Tool. It doesn't touch game processes, so anti-cheat has nothing to see.

**Why doesn't the popup show in my game?**
The game is in exclusive fullscreen, which draws over every window. Switch the game to borderless (most modern games default to it) or rely on the chime.

**Where do clips go?**
`Videos\Hindsight`, named after the window that was in front, like `Valorant 2026-10-29 21-14-08.mp4`. Change the folder in Settings.

**How much memory does it use?**
Settings shows the most the replay buffer can take with your settings. At 4K 60 fps on High it's around 400 MB for a minute; typical gameplay uses less.

**Does it phone home?**
No telemetry. It checks for updates, which you can turn off, and sends a problem report only when you press Send. See [Your data](#your-data).

<br>

## License

Hindsight is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE): use, study, change and share it for any noncommercial purpose. FFmpeg is included as unmodified LGPL 2.1 shared libraries; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Credits

Built on [Tauri](https://tauri.app), [windows-rs](https://github.com/microsoft/windows-rs), [FFmpeg](https://ffmpeg.org) (via [ffmpeg-sys-next](https://github.com/zmwangx/rust-ffmpeg-sys) and the [BtbN builds](https://github.com/BtbN/FFmpeg-Builds)) and Direct2D.

<div align="center">

<br>

<sub>Hindsight · instant replay for Windows · press a key, keep the last minute</sub><br>
<sub>© 2026 <a href="https://github.com/TheOriUHD">TheOriUHD</a></sub>

</div>
