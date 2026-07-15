#!/usr/bin/env python3
"""Capture frames from Fate/stay night REMASTERED via XWayland.

Key design: each space key press MUST produce exactly one capture.
If MAD detects the change and the frame stabilizes → capture early.
If MAD doesn't detect the change (too small) → force-capture on timeout.
If background animation prevents stability → force-capture on timeout.

Usage:
  capture_xwayland.py [--target-frames N] [--timeout SECONDS]
                      [--mad-threshold FLOAT] [--stable-seconds FLOAT]
                      [--advance-interval FLOAT] [--output-dir DIR]
"""
import argparse
import hashlib
import io
import json
import os
import subprocess
import sys
import threading
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DEFAULT_OUTPUT = os.path.join(REPO, "fixtures", "ocr-local", "eval-v2")
CROP = (380, 100, 2260, 1300)


def find_fate_window():
    result = subprocess.run(
        ["xdotool", "search", "--name", "Fate"],
        capture_output=True, text=True, timeout=5,
        env={**os.environ, "DISPLAY": ":0"},
    )
    wids = result.stdout.strip().split("\n")
    return wids[0] if wids and wids[0] else None


def get_window_size(wid):
    result = subprocess.run(
        ["xdotool", "getwindowgeometry", "--shell", wid],
        capture_output=True, text=True, timeout=5,
        env={**os.environ, "DISPLAY": ":0"},
    )
    w, h = 2560, 1440
    for line in result.stdout.splitlines():
        if line.startswith("WIDTH="):
            w = int(line.split("=")[1])
        elif line.startswith("HEIGHT="):
            h = int(line.split("=")[1])
    return w, h


def advance_dialogue(wid):
    env = {**os.environ, "DISPLAY": ":0"}
    subprocess.run(["xdotool", "windowactivate", "--sync", wid],
                   timeout=3, capture_output=True, env=env)
    subprocess.run(["xdotool", "key", "space"],
                   timeout=2, capture_output=True, env=env)


def capture_frames(wid, output_dir, target_frames, mad_threshold,
                   stable_seconds, advance_interval, timeout_s,
                   existing_hashes, advance_event):
    """Capture frames. Each advance MUST produce one capture.

    advance_event: threading.Event set by the advance thread when space is pressed.
    The capture loop resets it and tracks when the last advance happened.
    """
    from PIL import Image

    win_w, win_h = get_window_size(wid)
    frame_size = win_w * win_h * 3

    cmd = [
        "gst-launch-1.0", "-q",
        "ximagesrc", f"xid={wid}", "use-damage=false",
        "!", "videoconvert",
        "!", f"video/x-raw,format=RGB,width={win_w},height={win_h}",
        "!", "fdsink",
    ]
    print(f"Capturing from window {wid} ({win_w}x{win_h})")
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    prev_gray = None
    best_candidate = None
    in_change = False  # True after MAD spike, waiting for stability
    cumulative_stable = 0.0
    last_stable_start = 0.0
    in_stable_streak = False
    last_advance_time = time.time()  # when last space was pressed
    pending = False  # we owe a capture for the current advance

    captured = 0
    start_time = time.time()
    os.makedirs(output_dir, exist_ok=True)
    frames = []
    frames_seen = 0
    force_timeout = max(1.0, advance_interval - 0.5)

    def compute_mad(g1, g2):
        return sum(abs(a - b) for a, b in zip(g1, g2)) / len(g1)

    def do_capture(img, reason):
        nonlocal captured, pending, in_change
        # The advance's owed capture is produced either way — clearing these
        # before the dedup check stops a duplicate frame from re-triggering
        # a save/hash cycle on every following frame until the scene changes.
        pending = False
        in_change = False
        cropped = img.crop(CROP)
        buf = io.BytesIO()
        cropped.save(buf, format="PNG")
        data = buf.getvalue()
        sha = hashlib.sha256(data).hexdigest()
        if existing_hashes and sha in existing_hashes:
            return False
        fname = f"f{captured:03d}.png"
        fpath = os.path.join(output_dir, fname)
        with open(fpath, "wb") as fh:
            fh.write(data)
        frames.append({"id": fname, "file": fname, "sha256": sha})
        captured += 1
        elapsed = time.time() - start_time
        print(f"  {fname} ({captured}/{target_frames}) "
              f"[{elapsed:.0f}s {reason}]",
              flush=True)
        return True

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
        img = Image.frombytes("RGB", (win_w, win_h), data)

        # MAD on text area only
        text_area = img.crop(CROP)
        small = text_area.resize((48, 30), Image.BILINEAR).convert("L")
        gray_data = list(small.tobytes())

        # Check if advance thread signaled a new space press
        if advance_event.is_set():
            last_advance_time = now
            pending = True
            advance_event.clear()

        if prev_gray is None:
            prev_gray = gray_data
            continue

        mad = compute_mad(gray_data, prev_gray)
        prev_gray = gray_data

        # State: waiting for change
        if not in_change:
            if mad > mad_threshold:
                in_change = True
                cumulative_stable = 0.0
                in_stable_streak = False
                best_candidate = img
        else:
            # State: waiting for stability
            if mad < mad_threshold:
                best_candidate = img
                if not in_stable_streak:
                    in_stable_streak = True
                    last_stable_start = now
            else:
                if in_stable_streak:
                    cumulative_stable += now - last_stable_start
                    in_stable_streak = False

            current_stable = cumulative_stable
            if in_stable_streak:
                current_stable += now - last_stable_start

            if current_stable >= stable_seconds:
                do_capture(best_candidate, f"stable {current_stable:.1f}s")

        # Force-capture: if pending and timeout since last advance
        if pending and (now - last_advance_time) >= force_timeout:
            do_capture(img, f"forced {now - last_advance_time:.1f}s")

    proc.terminate()
    proc.wait()
    return frames


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--output-dir", default=DEFAULT_OUTPUT)
    ap.add_argument("--target-frames", type=int, default=25)
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument("--mad-threshold", type=float, default=0.15)
    ap.add_argument("--stable-seconds", type=float, default=1.5)
    ap.add_argument("--advance-interval", type=float, default=3.0,
                    help="Seconds between space keypresses (0=disabled)")
    args = ap.parse_args()

    wid = find_fate_window()
    if not wid:
        print("ERROR: Fate window not found")
        return 1
    print(f"Fate window: {wid}")

    existing_hashes = set()
    old_final = os.path.join(REPO, "fixtures", "ocr-local", "eval", "final")
    if os.path.isdir(old_final):
        for f in os.listdir(old_final):
            h = hashlib.sha256(open(os.path.join(old_final, f), "rb").read()).hexdigest()
            existing_hashes.add(h)
        print(f"Loaded {len(existing_hashes)} existing frame hashes")

    # Shared event: advance thread sets it when space is pressed
    advance_event = threading.Event()
    stop_advance = threading.Event()

    if args.advance_interval > 0:
        def advance_loop():
            while not stop_advance.is_set():
                advance_dialogue(wid)
                advance_event.set()
                stop_advance.wait(args.advance_interval)

        print(f"Auto-advancing: space every {args.advance_interval}s")
        threading.Thread(target=advance_loop, daemon=True).start()

    raw_dir = os.path.join(args.output_dir, "raw")
    print(f"Capturing {args.target_frames} frames "
          f"(MAD>{args.mad_threshold}, stable>{args.stable_seconds}s)...")
    frames = capture_frames(
        wid, raw_dir, args.target_frames, args.mad_threshold,
        args.stable_seconds, args.advance_interval, args.timeout,
        existing_hashes, advance_event,
    )

    stop_advance.set()
    print(f"\nCaptured {len(frames)} frames")

    manifest = {
        "capture_date": time.strftime("%Y-%m-%d"),
        "game": "Fate/stay night REMASTERED",
        "crop_box": list(CROP),
        "mad_threshold": args.mad_threshold,
        "stable_seconds": args.stable_seconds,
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
