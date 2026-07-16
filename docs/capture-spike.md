# Phase 3 Wayland capture Spike

Date: 2026-07-16

## Scope and environment

The Spike compared two ways to consume a window selected through XDG Desktop
Portal ScreenCast on the reference Ubuntu 26.04 / GNOME Wayland machine:

- `ashpd 0.13.12` + direct `pipewire 0.10.0`;
- `ashpd 0.13.12` + `gstreamer 0.25.3` / `gstreamer-app 0.25.2`.

Observed system interfaces were ScreenCast v5 and GlobalShortcuts v1. System
libraries were PipeWire 1.6.2 and GStreamer 1.28.2. Both Spike implementations
used ScreenCast `CreateSession`, window-only `SelectSources`, `Start`, and
`OpenPipeWireRemote`, retained the Portal session until capture stopped, and
explicitly closed it afterward. The disposable sources and build trees stayed
under `/tmp` and are not production code.

## Results

Both implementations built with Rust 1.93.1 and captured 30 frames from the
same 2560x1440 user-selected window. GNOME negotiated packed BGRA without a
conversion step.

| Candidate | Cold release build | Peak RSS | Unique normal dependency nodes | 30-frame elapsed | Buffer result |
| --- | ---: | ---: | ---: | ---: | --- |
| direct PipeWire | 29.37 s | 699 MB | 84 | 708 ms | BGRA, 442,368,000 bytes total |
| GStreamer | 36.74 s | 942 MB | 115 | 742 ms | BGRA SystemMemory, 442,368,000 bytes total |

These are implementation-selection observations, not an end-to-end latency
benchmark. Portal interaction time, cold model load, OCR, NLP, and UI rendering
are excluded.

## Decision

Use direct `pipewire 0.10.0` behind `gla-capture-linux`. On the supported GNOME
environment it already provides an OCR-friendly packed format, has the smaller
dependency/build surface, and gives the adapter direct ownership of stream and
FD shutdown. GStreamer remains a rejected but viable fallback if a future
supported compositor cannot negotiate the required raw formats reliably.

The production implementation must not copy the disposable Spike. It is built
through TDD around a portable frame contract, normalized crop mapping, bounded
latest-frame flow, generation IDs, explicit Portal session close, and a
GlobalShortcuts-to-button fallback.

## Production environment verification

The retained `gla-capture-linux` adapter was then exercised against the real
GNOME portals with its ignored environment tests:

- ScreenCast selected `Fate/stay night REMASTERED Ver 1.4.2.391`, delivered a
  packed frame, stopped and joined the PipeWire worker, closed the Portal
  session, and closed the bounded frame flow.
- With `persist_mode=2`, the first session returned a single-use restore token.
  A second `SelectSources` sent that token; xdg-desktop-portal replaced it with
  GNOME restore data and restored the same Fate window. Both sessions delivered
  frames, and the test's post-stop process-FD bound passed.
- GlobalShortcuts v1 registered `manual-recognize` for application ID
  `dev.gla.GLA`; GNOME returned `Ctrl+Alt+Shift+R`, the real key press produced
  an `Activated` signal, and the shortcut session closed successfully.
- A simulated missing/zero GlobalShortcuts interface selects the application
  button fallback. Registration failure also degrades to that button rather
  than preventing capture.

For unsandboxed host applications, xdg-desktop-portal derives identity from an
`app-<ApplicationID>...service/scope` user systemd unit and requires a matching
`<ApplicationID>.desktop` file. A test process launched directly from a shell
therefore receives `NotAllowed("An app id is required")`; this was separately
observed and is not treated as a missing Portal interface. The real shortcut
test used a temporary `NoDisplay` desktop identity and app unit, both removed
after verification. Phase 4 must preserve the application ID when wiring the
Flutter launch path; terminal/source-build launches retain the specified
application-button fallback.
