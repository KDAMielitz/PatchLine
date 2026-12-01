# Architecture: PatchLine (audio mixer, Windows desktop, core mixer loop)

> **Update 2026-11-30:** the UI is now native Rust (egui/eframe), not Tauri + React, to keep resource use low. Wherever this file says Tauri commands, React, Tailwind or webview, read it as direct calls on the in-process engine and egui widgets. The engine, DSP, schema and build order are unchanged. Design tokens live in `src/theme.rs` (mirrors `design/tokens.json`).

Reads: `recon.md`, `features.csv`. Note: recon coverage is thin (product page only), so anything marked (verify) should be checked against the manual or the user's own install before building.

A typical web stack (Next.js, hosted database, payments) does not fit. This is a real-time audio desktop app: no server, no auth, no payments. The "database" is a local file and the "API" is the boundary between the UI and the audio engine.

## Stack

| layer | choice | why |
| --- | --- | --- |
| audio engine | Rust, `cpal` for WASAPI shared/exclusive plus the `asio-sys` backend for A1 | no GC pauses on the audio thread, lock-free ring buffers, good Windows audio crates |
| DSP | own Rust code: biquad EQ, compressor, gate, limiter; `nnnoiseless` (RNNoise port) for denoiser | the original's DSP is theirs, so build your own |
| UI shell | Tauri 2 + React + TypeScript | small Windows binary, native webview, fast iteration. Alternative: WinUI 3 / C# if you prefer .NET |
| meters/faders | canvas, driven by engine meter events at ~30 Hz | avoids React re-render per sample |
| virtual devices | use an existing signed virtual cable (VB-Cable family, or Virtual Audio Cable) for B1-B3 and virtual strips v1 | writing a signed WDM driver is the XL part. Defer. |
| persistence | JSON preset file + SQLite (`rusqlite`) only if you want preset history | one local file, no server |
| MIDI | `midir` | MIDI learn |
| tests | `cargo test` for DSP and routing, Playwright against the webview for UI | |

One process split: UI process (webview) and the engine running on dedicated real-time threads inside the Rust backend. Never touch audio buffers from the UI thread.

## Engine design

```
[HW input n] --capture cb--> ring buf --> Strip n (gain, EQ, comp, gate, denoise, pan, mute/solo)
                                              |  routing matrix (8 strips x 8 buses, bool)
                                              v
                        Bus A1..A5 / B1..B3 (sum, EQ, limiter, mono, mute, gain)
                                              |
                              render cb --> [HW output / virtual device]
```

- Master clock = A1 output device (matches original: DSP rate set by A1). Other devices are resampled to it with drift correction (adaptive resampler on each ring buffer, target fill level).
- Internal clock mode: engine timer drives the graph with no device.
- Param changes: UI sends commands over a lock-free SPSC queue; audio thread applies at block boundaries with smoothing (no zipper noise).
- Meters: audio thread writes peak/RMS into atomics; a UI timer reads them.

## Schema (local SQLite, see `schema.sql`)

Local file, single user, so no `user_id`/RLS. Access rules: none needed, the OS file permission is the boundary. Tables: `presets`, `strips`, `buses`, `routes`, `devices_seen`, `midi_mappings`, `settings`. Times are unix seconds UTC integers. Strips and buses are rows keyed to a preset, so a preset is a full mixer snapshot.

Hard constraints in the DB: one `routes` row per (preset, strip, bus) via primary key; `check` on gain range (-60..+12 dB) and strip/bus index ranges.

### Updates after the screenshots and design pass

- **Virtual devices are 8-channel.** Each virtual input (3) and virtual output B1-B3 shows up in Windows as a separate 8-channel device. v1 uses an installed third-party virtual cable, but 3 virtual ins plus 3 virtual outs means three cable pairs (or a driver you write). Plan the engine around 8-channel buses (FL, FR, FC, LFE, SL, SR, BL, BR) from the start.
- **Per-app volume on virtual strips** (feature row, should): uses the Windows audio session API (`IAudioSessionManager2`) on the virtual render endpoint to list sessions and set per-session volume/mute. Runtime state only, with remembered settings in `app_volumes`.
- **Special FX bus:** reverb and delay are sends from every strip, mixed to a shared FX bus, then returned to buses via `fx_return`. Own reverb (Freeverb or FDN) and a delay line. A separate editor window (S09).
- **Player/recorder (S10):** file decode with `symphonia`, record to WAV with `hound`, both off the audio thread via a ring buffer to a disk thread.
- **Bus modes:** normal, up-mix, stereo repeat (list to verify against the manual) change how a bus maps channels.
- **UI tokens:** the UI uses `planning/design/tokens.*` with Tailwind mapping. Meters and the XY pads are canvas, faders and knobs are custom sliders with ARIA.

New commands: `set_strip_name`, `set_special_fx`, `list_app_sessions`, `set_app_volume`, `player_load/play/stop/seek`, `recorder_start/stop`. New event: `app_sessions_changed`.

## "API": UI to engine commands (Tauri commands/events)

| name | what it does | caller | input | output | flow |
| --- | --- | --- | --- | --- | --- |
| list_devices | enumerate input/output devices and drivers | UI | none | Device[] | F01 |
| set_strip_device | bind device to a hardware strip | UI | strip, device_id | ok / error | F01 |
| set_bus_device | bind device to A1-A5 (driver choice) | UI | bus, device_id, driver | ok / error | F01, F04 |
| set_param | gain, mute, solo, mono, pan, eq/comp/gate/denoise params | UI, MIDI | target, param, value | none (async ack) | F01, F03 |
| set_route | strip -> bus on/off | UI | strip, bus, bool | none | F01, F02 |
| get_state | full mixer snapshot | UI | none | MixerState | all |
| load_preset / save_preset | persist mixer state | UI | name | ok | all |
| set_engine | sample rate, buffer, sync delay, internal clock | UI | settings | ok, engine restart | F04 |
| midi_learn_start/stop | map control to MIDI message | UI | control_ref | mapping | F05 |
| event: meters | peak per channel | engine | 30 Hz | UI | S01 |
| event: device_changed | device added/removed | engine | | UI | edge cases |
| event: engine_error | xrun, device lost, exclusive conflict | engine | | UI toast | F01, F04 |

No webhooks, no cron jobs, no outbound network. Only official public OS audio APIs and the user's own devices. Do not inspect or copy Voicemeeter's own driver or private interfaces.

## The parts that bite

- **Clock drift** between devices: different crystals drift, so buffers under/overrun and click. Needs adaptive resampling per input. Biggest correctness risk.
- **Latency**: shared-mode WASAPI adds ~10-30 ms; exclusive mode and ASIO are lower but exclusive blocks other apps. Make buffer size and mode user-visible (S06).
- **Real-time safety**: no allocation, locks or logging on the audio thread.
- **Device hot-plug**: devices vanish mid-stream. Strip must fall to silence and keep its binding for re-attach (verify original behaviour).
- **Feedback loops**: routing a bus back into a strip through a virtual device. Detect and warn.
- **Sample-rate and channel-count mismatch** across devices, up to 8 channels, mix-down.
- **Virtual devices**: need a signed driver. v1 depends on a third-party cable being installed.
- **Denoiser** runs at 48 kHz in 10 ms frames: needs resampling around it.
- **Clipping/limits**: float internally, limiter on buses.
- **Windows privacy/permissions**: microphone access toggle can silently give zeros.

## Build order

1. **Vertical slice**: one hardware mic strip -> gain fader -> mute -> A1 output (WASAPI shared), meter on the UI, device pickers. Screens S01, S02, S03. Commands: list_devices, set_strip_device, set_bus_device, set_param, meters event. Proves engine + UI + threading.
2. **Must-haves** (features.csv): all 5 hardware strips and A1-A5, routing matrix (`set_route`), mute/solo/mono, bus gain/mute/mono, sample rate and buffer settings (S06), clock drift handling, virtual strips and B1-B3 via external cable. Screens S01-S03, S06. Tables: strips, buses, routes, settings.
3. **Should-haves**: presets (save/load), internal clock, strip EQ, compressor, gate, denoiser, pan, bus EQ, limiter, sync delay. Screens S04, S05.
4. **Could-haves**: MIDI learn (S08), ASIO on A1, virtual ASIO, FX sends, mix-down.
5. **Later slices**: VBAN, macro buttons, recorder, patch/composite, own driver.
6. **Later**: improvements based on what users of similar mixers complain about, if this ever ships publicly.

## Code layout for the next build phase: group by feature

Organise `src/` by feature, so everything for one feature (types, logic, UI, tests) sits together, with only a few small shared folders. The current flat files (`dsp.rs`, `engine.rs`, `meter.rs`, `theme.rs`, `ui.rs`) get moved into this shape when the next phase starts. Use modules and `mod.rs` files instead of one big file per layer.

```
src/
  main.rs
  app.rs              window setup and top-level wiring only
  audio/              devices, streams, ring buffers, clock/resampling, the engine thread
  mixer/              strips, buses, the routing matrix, mute/solo/mono
  processing/         per-strip and per-bus DSP: eq, compressor, gate, denoiser, limiter
  fx/                 shared reverb and delay, send/return
  recorder/           player and recorder
  midi/               MIDI learn and mappings
  presets/            save/load mixer state (SQLite, see schema.sql)
  settings/           sample rate, buffer, sync delay, app options
  ui/                 one sub-folder per feature screen (strip, master, devices, reverb_editor, ...)
    theme.rs          design tokens, the only place with colour values
  util/               small shared helpers (dB maths, meter maths, smoothing)
```

Rules:
- A feature folder owns its data types, its logic, its unit tests and its UI widgets. Other features use it only through its public functions.
- Group files that belong together, even if there are only two or three of them. Do not create a folder for a single small file.
- Shared code goes in `util/` only when two or more features need it.
- The audio thread code stays free of UI types, and UI code never touches ring buffers directly.
