# Recon map: Voicemeeter Potato (Windows desktop)

Scope: core mixer loop (inputs -> strips -> buses -> outputs, routing, gain/mute/solo, per-strip EQ/comp/gate basics, device selection). Macro buttons, VBAN, Matrix, recorder, Patch/Composite deferred.
For: the user's own use
Date: 2026-11-30

## Sources

| # | source | URL | notes |
| --- | --- | --- | --- |
| 1 | product/spec page | https://vb-audio.com/Voicemeeter/potato.htm | read. I/O counts, drivers, processing list, licence |
| 2 | base Voicemeeter page | https://vb-audio.com/Voicemeeter/index.htm | read, comparison only |
| 3 | Potato user manual PDF | https://vb-audio.com/Voicemeeter/VoicemeeterPotato_UserManual.pdf | NOT read: over the 10 MB fetch limit. Needs manual download |
| 4 | Remote API docs | https://vb-audio.com/Voicemeeter/remote-api.htm | 404, URL wrong. Find the correct link on VB-Audio's site |
| 5 | user guides | https://voicemeeter.com/user-guides/ | linked from #1, not read |
| 7 | official screenshots | https://vb-audio.com/Voicemeeter/potato.htm | saved in `screens/` (5 jpgs). Main window: 5 hardware + 3 virtual strips left, master/bus section right with A1-A5 selector top right, cassette player panel. Each strip carries its own route buttons (A1-A3, B1-B3), mono/solo/mute, vertical fader with dB bubble, Intellipan pad, Comp/Gate "Audibility" knobs, reverb/delay sends. Virtual strips use EQ knobs and list connected apps. Dark blue-grey skin, mint-green faders. Reference only, never shipped. |
| 6 | user's own install | n/a | best source for screens and states. Needs the user to drive it and share screenshots |

Coverage is thin: no UI guide was read. Screens, components and the data model below are mostly **inferred** and marked so. Closing sources 3, 4 and 6 is the first job before further architecture work.

## Core loop

Route any number of audio sources (5 physical mics/line-ins, 3 virtual inputs fed by apps) through per-strip gain/processing to chosen output buses (5 hardware A1-A5, 3 virtual B1-B3), watching levels live.

## Screens

| ID | screen | route / how to reach | purpose | key components | states seen |
| --- | --- | --- | --- | --- | --- |
| S01 | Main mixer window | app launch | the whole core loop | Top bar: logo, VBAN button, A1-A5 hardware-out selector (shows device, sample rate, buffer e.g. "44.1kHz / 256"), Menu, minimise, close. Left: 5 hardware strips (renamable, device name under title). Middle: 3 virtual strips. Right: Special FX panel, cassette player/recorder, master section. (seen in screenshots) | empty ("Select Input Device"), filled, clipping (Lim readout), muted, device rate/buffer shown |
| S01a | Hardware strip | part of S01 | one physical input | name + device label; Intellipan XY pad (Voice / Color Panel / fx echo / brightness); Comp, Audibility, Gate knobs; Reverb, Special FX, Delay knobs with Post buttons; External FX Send 1/2; route buttons A1-A5, B1-B3; mono, solo, mute; vertical meter + fader with dB bubble | muted (red), routed (green), limiter active |
| S01b | Virtual strip | part of S01 | one virtual input fed by Windows apps | name + virtual device and "rate - buffer" label; Equalizer knobs (Treble, Mid, Bass); front/rear and L/R 3D pan pad; list of connected apps each with its own slider and M(ute) button; route buttons; M.C., solo, mute; fader | no apps connected, apps listed |
| S01c | Master section | part of S01 | the 8 buses A1-A5, B1-B3 | per bus: SEL, mode button ("Normal mode" etc.), FX RET knobs, mono, EQ, Mute, fader and meter; grouped "Physical" and "Virtual" | selected, muted, EQ on |
| S09 | JustVerb III reverb window | click the Reverb tile in Special FX | edit the internal reverb | Plate/Room/Hall type, Dry/Wet/Pre-delay/E.Ref/Decay, 7 presets x 3 sizes, 3-band EQ with graph, A/B slots, Reset, bypass | default, preset chosen |
| S10 | Cassette player/recorder | part of S01 | play an audio file or record a bus | file name, time, sample rate/channels, transport (rew, ff, play, stop, record), record-to-bus tag (e.g. A4) | empty ("Click to select audio file"), playing, recording |
| S02 | Hardware input device picker | click strip name (inferred) | choose device and driver per input strip | device list, driver type labels (WDM/KS/MME) | device missing (unverified) |
| S03 | Hardware out device picker | A1-A5 selector (inferred) | choose output device and driver | device list, driver type; ASIO only on A1 | device missing, ASIO busy (unverified) |
| S04 | Strip EQ / processing panel | strip EQ/Comp/Gate controls (inferred) | 6-band parametric EQ, compressor, gate, denoiser | knobs, band graph | default, bypassed |
| S05 | Bus master EQ / settings | bus controls (inferred) | 6-cell parametric EQ, limiter, mono, mute | EQ graph, per-channel gain/delay | default |
| S06 | System settings | menu | sample rate (from A1), buffer, physical output sync delay, internal clock | numeric fields, checkboxes | (inferred) |
| S07 | About / licence | menu | donationware nag after 30 days | modal | trial expired |
| S08 | MIDI learn | strip control right-click (inferred) | map faders/mute/solo/M.C. to MIDI | learn mode state | learning, mapped |

## Flows

```
F01 Set up a mic and hear it on headphones
    S01 -> S02 (pick mic) -> S01 (route to A1) -> S03 (pick headphones on A1)
    happy path clicks: ~5 (unverified)
    edge: device missing, sample-rate mismatch, exclusive-mode conflict, feedback loop

F02 Send mic + game audio to a virtual bus for streaming
    S01 (route strips to B1) -> apps record from the B1 virtual device
    edge: virtual device not installed, app sees no B1 device

F03 Shape a voice
    S01 -> S04 (EQ, comp, gate, denoiser)
    edge: clipping after boost, gate chopping words

F04 Change latency / sample rate
    S01 -> S06 -> restart audio engine
    edge: ASIO only on A1, A2-A5 inherit/resync

F05 Control by MIDI
    S01 -> S08 (learn) -> hardware controller moves a fader
```

Added from the screenshots: F06 Apps appear as their own virtual-strip entries (S01b): an app playing to the Voicemeeter virtual device shows up in the strip with its own slider and mute. F07 Open reverb editor (S01 -> S09, pick preset, 1-2 clicks). F08 Play a file or record a bus (S10).

Virtual device model seen in the connection diagram: 3 virtual inputs (VAIO, AUX, VAIO3) each show up in Windows as a playback device, 8 channels, which apps play to. Virtual outputs B1-B3 show up as Windows recording devices, 8 channels each. Hardware inputs are stereo pairs. Hardware outputs A1-A5 are 8 channels (FL, FR, FC, LFE, SL, SR, BL, BR). Windows exposes these as separate devices, which is why a signed driver is the hard part. ASIO and "insert" ports are separate.

## Components

| component | variants | states | used on |
| --- | --- | --- | --- |
| Vertical gain fader | strip, bus | default, dragging, muted | S01 |
| Level meter (peak) | per-channel | idle, signal, clip | S01 |
| Mute / Solo / Mono toggle | strip, bus | off, on | S01 |
| Route button (A1-A5, B1-B3) | per strip | off, on | S01 |
| Rotary knob | comp, gate, denoiser, pan | default, active | S01, S04 |
| Parametric EQ graph | 6-band strip, 6-cell bus | default, bypassed | S04, S05 |
| Device selector dropdown | in/out | no device, selected, missing | S02, S03 |
| Modal dialog | about, settings | open | S06, S07 |
| Intellipan XY pad | voice / color panel | default, dragging | S01a |
| 3D pan pad (front/rear, L/R) | virtual strip | default, dragging | S01b |
| Knob with value readout and Post toggle | reverb, delay, send, EQ | default, active | S01a, S01b, S01c |
| Bus mode button ("Normal mode", up-mix, stereo repeat) | master | cycles modes | S01c |
| Per-app mini slider + M button | app list | default, muted | S01b |
| Transport buttons | cassette | idle, playing, recording | S10 |
| Preset button grid | reverb | selected | S09 |
| Renamable strip title | strip | editing | S01a, S01b |

## Inferred data model

```
Strip      id, kind (hardware|virtual), index 0-7, device_id, gain_db, mute, solo, mono,
           pan, routes {A1..A5,B1..B3: bool}, eq, comp, gate, denoiser, limiter
           evidence: potato.htm strip processing list. confidence: medium (field names guessed)
Bus        id, name (A1-A5|B1-B3), device_id, driver (WDM|KS|MME|ASIO), gain_db, mute, mono,
           eq (6 cells), limiter, per-channel gain/delay
           evidence: potato.htm bus list. confidence: medium
Device     id, name, driver, channels (1-8), sample_rates
           evidence: potato.htm I/O specs. confidence: high
EngineSettings  sample_rate (from A1), buffer, sync_delay_ms, internal_clock
           evidence: potato.htm. confidence: medium
MidiMapping control_ref, midi_msg. evidence: potato.htm "Learn". confidence: guess
```

Additions from screenshots: Strip also has name (editable), intellipan_x/y, comp, gate, reverb_send, delay_send, post flags, ext_fx_send1/2, and for virtual strips `apps[]` (name, volume, mute) and `M.C.` flag (confidence medium). Bus also has `mode` (normal, up-mix, ...) and fx_return levels. SpecialFx: reverb preset/params, delay on/off, ext FX return routing per bus (confidence medium). Recorder: file, position, record target bus. Strip device label shows sample rate and buffer.

Relationships: Strip n-m Bus (routing matrix), Device 1-n Strip/Bus, EngineSettings 1-1 app.

## Feature matrix

See `features.csv`. Must: 11, should: 13, could: 11, skip: 5.

## Out of scope (cannot or should not be cloned)

- VB-Audio's signed virtual audio drivers (VB-Cable style). Needs Microsoft driver signing. Use the existing VB-Cable or write a driver separately.
- JustVerb 3 and C5 FX (VB-Audio's own DSP). Build your own reverb/comp instead.
- Original branding, skins, icons, manual text.
- VBAN-FRAME, Matrix, Macro Buttons: separate products.

## Size

Screens 12 (S01-S10 incl. S01a-c), flows 8, entities 7 (adds SpecialFx, Recorder). The cassette recorder is visible in the core window, so consider moving "recorder" from skip to could in features.csv, and add per-app volume on virtual strips and bus modes as should/could rows. Hard parts: (1) the virtual audio device/driver for B1-B3 and virtual strips, (2) low-latency multi-device audio with clock drift between devices, (3) WASAPI/ASIO/KS device handling and sample-rate conversion. Size: **L** with an existing virtual cable for B buses, **XL** if writing your own driver.
