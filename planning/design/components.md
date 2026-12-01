# Components (from recon S01-S10; every label written fresh, icons from Lucide or Phosphor)

Shared rules: every control is a real element (button, input type=range, role=slider for custom knobs) with a visible 2px accent focus ring; never colour alone (muted/solo/routed also change text or icon); arrow keys move sliders and knobs (shift = x10, double-click resets); touch targets are small by design on desktop, but hit areas get 4px padding.

Fader (strip, bus)
  variants  strip (vertical, 170px), bus (vertical, narrower)
  states    default, hover, dragging, focus-visible, disabled (no device), muted (dimmed)
  tokens    track border, knob raised, readout text sm mono
  a11y      role=slider, aria-valuemin -60, max +12, aria-valuetext "-6.0 dB"; arrows 0.5 dB, shift 3 dB, home/double-click 0 dB
  used on   S01a, S01b, S01c

Level meter
  variants  mono, stereo
  states    idle, signal (meter-low/mid/high bands), clipped (latched until click)
  a11y      aria-hidden; a visible dB peak readout is available, clipping also shows a text "CLIP"
  used on   S01a, S01b, S01c

Toggle button (mute, solo, mono, EQ, SEL)
  variants  mute (danger when on), solo (warning), mono, select
  states    off, on, hover, focus-visible, disabled
  a11y      <button aria-pressed>, label is the text itself
  used on   S01a, S01b, S01c

Route button (A1-A5, B1-B3)
  variants  hardware bus (A), virtual bus (B)
  states    off, on (accent fill, on-accent text), disabled (bus has no device, still toggleable)
  a11y      aria-pressed, aria-label "Route strip 2 to A1"
  used on   S01a, S01b

Knob
  variants  small (34px), with value readout, with Post toggle
  states    default, hover, dragging, focus-visible, bypassed
  a11y      role=slider, same keys as the fader, readout always visible as text
  used on   S01a, S01b, S01c, S04

XY pad (Intellipan, 3D pan)
  states    default, dragging, focus-visible
  a11y      role=application with two hidden sliders, arrows move 1 unit
  used on   S01a, S01b

Device selector
  variants  input strip, output bus (with driver badge)
  states    no device, selected, device missing (warning icon + text), opening
  a11y      menu button pattern, list is typeahead searchable
  used on   S02, S03

App list row (virtual strip)
  states    active, muted
  tokens    row text sm, mini slider, M toggle
  a11y      one slider and one toggle per row, labelled with the app name
  used on   S01b

Bus mode button
  states    normal, up-mix, stereo repeat (cycles); a menu on right-click
  used on   S01c

Reverb editor window
  variants  type tabs, preset grid (7x3), parameter row, EQ graph
  states    default, preset selected, bypassed
  used on   S09

Transport (player/recorder)
  states    idle, playing, recording (danger pulse + text "REC"), no file
  a11y      standard buttons with labels, time as text
  used on   S10

Modal / menu
  states    open, focus trapped, Esc closes
  used on   S06, S07, S08

Toast
  variants  info, warning, error (device lost, xrun, exclusive-mode conflict)
  a11y      role=status / role=alert for errors
  used on   all
