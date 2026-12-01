# Build log

Stack changed from Tauri + React to a native Rust UI (egui via eframe), at the user's request, to keep resource use low. Engine code (dsp.rs, engine.rs) is unchanged by that switch.

| ID | date | status | missing / notes |
| --- | --- | --- | --- |
| S01 main window (slice) | 2026-11-30 | partial | Strip 1 is live (input picker, gain fader, mute, meter, clip flag). Strips 2-8 are disabled placeholders. Master section, routing buttons, solo, mono, pan and EQ not built. |
| S03 output picker (A1) | 2026-11-30 | partial | A1 only. No driver choice, no A2-A5, no B1-B3. |

## Known limits of the slice
- Input and output must run at the same sample rate (no resampler). The output default rate is the master clock.
- No clock-drift correction between devices, so long runs can drift or glitch.
- f32 stream format only.
- Devices are identified by name, so two devices with the same name collide.
- Audio path verified by unit tests (DSP, meter maths) and by launching the app for a few seconds without a crash. It has NOT been verified by ear or with a loopback test: nobody has confirmed sound passes through yet.

## Harder than expected
- Nothing yet. The drift/resampling work will be bigger than the slice suggested.
