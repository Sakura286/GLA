#!/usr/bin/env python3
"""Capture frames from a game window via XDG ScreenCast Portal + PipeWire.

Uses the ScreenCast Portal through D-Bus (Gio) to get a PipeWire video stream,
then captures frames via GStreamer, deduplicates using MAD on downscaled
grayscale, and crops to the text area.

Usage:
  capture_holdout.py [--output-dir DIR] [--crop X,Y,W,H]
                     [--target-frames N] [--mad-threshold FLOAT]
                     [--timeout SECONDS] [--restore-token FILE]
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys
import time

import gi
gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DEFAULT_OUTPUT = os.path.join(REPO, "fixtures", "ocr-local", "eval-v2")
DEFAULT_CROP = "380,100,2260,1300"


class PortalCapture:
    """XDG ScreenCast Portal capture via D-Bus."""

    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        self.proxy = Gio.DBusProxy.new_sync(
            self.bus, Gio.DBusProxyFlags.NONE, None,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.ScreenCast",
            None,
        )
        self.session_path = None
        self.pipewire_fd = -1
        self.node_id = 0
        self.stream_width = 0
        self.stream_height = 0
        self.restore_token = None
        self._loop = None
        self._result = {}
        self._sub_id = self.bus.signal_subscribe(
            "org.freedesktop.portal.Desktop",
            "org.freedesktop.portal.Request",
            "Response",
            None, None,
            Gio.DBusSignalFlags.NONE,
            self._on_response,
        )

    def _on_response(self, conn, sender, path, iface, signal, params):
        resp = params.unpack()
        self._result["code"] = resp[0]
        self._result["results"] = dict(resp[1]) if len(resp) > 1 else {}
        if self._loop:
            self._loop.quit()

    def _call_and_wait(self, method, variant, timeout_ms=30000):
        self._result = {}
        self._loop = GLib.MainLoop()
        self.proxy.call_sync(method, variant, Gio.DBusCallFlags.NONE, timeout_ms, None)
        self._loop.run()
        self._loop = None
        return self._result.get("code", -1), self._result.get("results", {})

    def create_session(self):
        code, results = self._call_and_wait("CreateSession", GLib.Variant("(a{sv})", ({
            "handle_token": GLib.Variant("s", "sc1"),
            "session_handle_token": GLib.Variant("s", "sc1"),
        },)))
        if code == 0:
            self.session_path = results.get("session_handle", "")
            print(f"Session: {self.session_path}")
        return code == 0

    def select_sources(self, restore_token=None):
        opts = {
            "handle_token": GLib.Variant("s", "sc2"),
            "types": GLib.Variant("u", 2),  # 2=window, 1=monitor
            "multiple": GLib.Variant("b", False),
        }
        if restore_token:
            opts["restore_token"] = GLib.Variant("s", restore_token)
        code, results = self._call_and_wait("SelectSources",
            GLib.Variant("(oa{sv})", (self.session_path, opts)))
        if code == 0:
            self.restore_token = results.get("restore_token")
        return code == 0

    def start(self):
        print("Waiting for window selection dialog... (select the game window)")
        code, results = self._call_and_wait("Start",
            GLib.Variant("(osa{sv})", (self.session_path, "", {
                "handle_token": GLib.Variant("s", "sc3"),
            })), timeout_ms=60000)
        if code == 0:
            self.pipewire_fd = results.get("fd", -1)
            streams = results.get("streams", [])
            if streams:
                s = streams[0]
                # Streams may be GLib Variants — unpack if needed
                if hasattr(s, 'unpack'):
                    s = s.unpack()
                self.node_id = s[0]
                if len(s) > 1 and isinstance(s[1], dict):
                    size = s[1].get("size", (0, 0))
                    self.stream_width = size[0]
                    self.stream_height = size[1]
            self.restore_token = results.get("restore_token", self.restore_token)
            print(f"Capture started: node={self.node_id} {self.stream_width}x{self.stream_height}")
        return code == 0

    def close(self):
        self.bus.signal_unsubscribe(self._sub_id)


def capture_frames(pipewire_fd, node_id, output_dir, crop_box,
                   target_frames, mad_threshold, timeout_s,
                   existing_hashes=None, stable_seconds=1.5):
    """Capture frames with cumulative stability tracking.

    State machine:
    - MONITORING: wait for change (MAD > threshold)
    - STABILIZING: accumulate stable time. When cumulative stable time
      >= stable_seconds, capture the latest stable frame.

    Cumulative tracking means brief MAD spikes during typewriter effect
    don't reset the timer — only the total stable time matters.
    """
    from PIL import Image

    x0, y0, x1, y1 = crop_box
    frame_w, frame_h = 2560, 1440
    frame_size = frame_w * frame_h * 3

    cmd = [
        "gst-launch-1.0", "-q",
        "pipewiresrc", f"fd={pipewire_fd}", f"path={node_id}",
        "!", "videoconvert",
        "!", f"video/x-raw,format=RGB,width={frame_w},height={frame_h}",
        "!", "fdsink",
    ]
    print(f"GStreamer: capturing at {frame_w}x{frame_h}")
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    MONITORING, STABILIZING = 0, 1
    state = MONITORING
    prev_gray = None
    cumulative_stable = 0.0  # accumulated stable time in seconds
    last_stable_start = 0.0  # when current stable streak began
    in_stable_streak = False
    best_candidate = None

    captured = 0
    start_time = time.time()
    os.makedirs(output_dir, exist_ok=True)
    frames = []
    frames_seen = 0

    def compute_mad(g1, g2):
        return sum(abs(a - b) for a, b in zip(g1, g2)) / len(g1)

    while captured < target_frames:
        data = proc.stdout.read(frame_size)
        if len(data) < frame_size:
            if time.time() - start_time > timeout_s:
                print(f"Timeout ({timeout_s}s)")
                break
            if proc.poll() is not None:
                print("GStreamer exited")
                break
            continue

        frames_seen += 1
        now = time.time()
        img = Image.frombytes("RGB", (frame_w, frame_h), data)
        small = img.resize((64, 36), Image.BILINEAR).convert("L")
        gray_data = list(small.tobytes())

        if prev_gray is None:
            prev_gray = gray_data
            continue

        mad = compute_mad(gray_data, prev_gray)
        prev_gray = gray_data

        if state == MONITORING:
            if mad > mad_threshold:
                state = STABILIZING
                cumulative_stable = 0.0
                in_stable_streak = False
                best_candidate = img
        elif state == STABILIZING:
            if mad < mad_threshold:
                # Stable frame
                best_candidate = img
                if not in_stable_streak:
                    in_stable_streak = True
                    last_stable_start = now
            else:
                # Unstable (typewriter tick) — accumulate what we had
                if in_stable_streak:
                    cumulative_stable += now - last_stable_start
                    in_stable_streak = False

            # Check if enough cumulative stable time
            current_stable = cumulative_stable
            if in_stable_streak:
                current_stable += now - last_stable_start

            if current_stable >= stable_seconds:
                # Text is fully displayed — capture
                cropped = best_candidate.crop((x0, y0, x1, y1))
                fname = f"f{captured:03d}.png"
                fpath = os.path.join(output_dir, fname)
                cropped.save(fpath)

                sha = hashlib.sha256(open(fpath, "rb").read()).hexdigest()
                if existing_hashes and sha in existing_hashes:
                    os.remove(fpath)
                    state = MONITORING
                    continue

                frames.append({"id": fname, "file": fname, "sha256": sha})
                captured += 1
                elapsed = now - start_time
                print(f"  {fname} ({captured}/{target_frames}) "
                      f"[{elapsed:.0f}s stable={current_stable:.1f}s]",
                      flush=True)
                state = MONITORING

    proc.terminate()
    proc.wait()
    return frames


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--output-dir", default=DEFAULT_OUTPUT)
    ap.add_argument("--crop", default=DEFAULT_CROP)
    ap.add_argument("--target-frames", type=int, default=100)
    ap.add_argument("--mad-threshold", type=float, default=0.6)
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument("--restore-token",
                    default=os.path.join(REPO, "fixtures", "ocr-local", ".screencast_restore_token"))
    ap.add_argument("--auto-advance", type=float, default=0,
                    help="Send space keystroke every N seconds to advance dialogue (0=disabled)")
    args = ap.parse_args()

    crop_box = tuple(int(x) for x in args.crop.split(","))

    # Load existing frame hashes
    existing_hashes = set()
    old_final = os.path.join(REPO, "fixtures", "ocr-local", "eval", "final")
    if os.path.isdir(old_final):
        for f in os.listdir(old_final):
            h = hashlib.sha256(open(os.path.join(old_final, f), "rb").read()).hexdigest()
            existing_hashes.add(h)
        print(f"Loaded {len(existing_hashes)} existing frame hashes")

    # Restore token
    restore_token = None
    if args.restore_token and os.path.exists(args.restore_token):
        restore_token = open(args.restore_token).read().strip()
        print(f"Restore token: {restore_token[:20]}...")

    # Portal capture
    cap = PortalCapture()
    if not cap.create_session():
        print("ERROR: CreateSession failed")
        return 1

    if not cap.select_sources(restore_token=restore_token):
        print("ERROR: SelectSources failed")
        return 1

    if not cap.start():
        print("ERROR: Start failed (did you select the game window?)")
        return 1

    # Save restore token
    if cap.restore_token and args.restore_token:
        with open(args.restore_token, "w") as f:
            f.write(cap.restore_token)
        print(f"Saved restore token")

    # Auto-advance: focus Fate window and send space in background
    import threading
    stop_advance = threading.Event()
    fate_wid = None
    def advance_loop():
        nonlocal fate_wid
        try:
            result = subprocess.run(["xdotool", "search", "--name", "Fate"],
                                  capture_output=True, text=True, timeout=5,
                                  env={**os.environ, "DISPLAY": ":0"})
            fate_wid = result.stdout.strip().split("\n")[0] if result.stdout.strip() else None
        except Exception:
            pass
        if not fate_wid:
            print("WARNING: Could not find Fate window for auto-advance")
            return
        print(f"Auto-advance: focusing window {fate_wid} every {args.auto_advance}s")
        while not stop_advance.is_set():
            try:
                # Focus + key (works on XWayland for Proton games)
                subprocess.run(
                    ["xdotool", "windowactivate", "--sync", fate_wid],
                    timeout=3, capture_output=True,
                    env={**os.environ, "DISPLAY": ":0"})
                subprocess.run(
                    ["xdotool", "key", "--window", fate_wid, "space"],
                    timeout=2, capture_output=True,
                    env={**os.environ, "DISPLAY": ":0"})
            except Exception:
                pass
            stop_advance.wait(args.auto_advance)

    if args.auto_advance > 0:
        print(f"Auto-advancing: space every {args.auto_advance}s")
        adv_thread = threading.Thread(target=advance_loop, daemon=True)
        adv_thread.start()

    # Capture
    raw_dir = os.path.join(args.output_dir, "raw")
    print(f"\nCapturing {args.target_frames} frames (crop={crop_box}, timeout={args.timeout}s)...")
    frames = capture_frames(
        cap.pipewire_fd, cap.node_id, raw_dir, crop_box,
        args.target_frames, args.mad_threshold, args.timeout,
        existing_hashes,
    )

    stop_advance.set()
    cap.close()

    print(f"\nCaptured {len(frames)} frames to {raw_dir}")

    manifest = {
        "capture_date": time.strftime("%Y-%m-%d"),
        "game": "Fate/stay night REMASTERED",
        "crop_box": list(crop_box),
        "mad_threshold": args.mad_threshold,
        "n_frames": len(frames),
        "frames": frames,
    }
    mp = os.path.join(args.output_dir, "capture_manifest.json")
    with open(mp, "w") as f:
        json.dump(manifest, f, indent=2)
    print(f"Manifest: {mp}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
