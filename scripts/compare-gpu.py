#!/usr/bin/env python3
"""Measure Linux client render time and real X11 presentations on one Intel GPU."""

import argparse
import ctypes as c
import itertools
import json
import os
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path


class Present:
    """Subscribe to X11 PresentCompleteNotify, independently of either framework."""

    def __init__(self, window):
        self.x = c.CDLL("libxcb.so.1")
        self.libc = c.CDLL(None)
        self.libc.free.argtypes = (c.c_void_p,)
        self.x.xcb_connect.restype = c.c_void_p
        self.x.xcb_generate_id.restype = c.c_uint32
        self.x.xcb_request_check.restype = c.c_void_p
        self.x.xcb_poll_for_event.restype = c.c_void_p
        self.conn = c.c_void_p(self.x.xcb_connect(None, None))
        if self.x.xcb_connection_has_error(self.conn):
            raise RuntimeError("Cannot open DISPLAY")
        self.event_id = self.x.xcb_generate_id(self.conn)
        present = c.CDLL("libxcb-present.so.0")
        cookie = present.xcb_present_select_input_checked(
            self.conn, self.event_id, window, 2
        )
        error = self.x.xcb_request_check(self.conn, cookie)
        if error:
            self.libc.free(error)
            raise RuntimeError(
                "X11 Present extension not available for the test window"
            )

    def drain(self):
        times = []
        skipped = 0
        while event := self.x.xcb_poll_for_event(self.conn):
            try:
                if c.c_uint8.from_address(event).value & 0x7F != 35:
                    continue
                # XCB inserts full_sequence after byte 32. UST ends at byte 32.
                kind, what, mode, event_id, _, _, ust = struct.unpack_from(
                    "=HBBIIIQ", c.string_at(event, 32), 8
                )
                if kind != 1 or what != 0 or event_id != self.event_id:
                    continue
                if mode == 2:
                    skipped += 1
                else:
                    times.append(ust)
            finally:
                self.libc.free(event)
        return times, skipped

    def observe(self, seconds, poll=None):
        # Drain frequently. An idle XCB reader can exhaust the client's event queue.
        end = time.monotonic() + seconds
        times = []
        skipped = 0
        while (remaining := end - time.monotonic()) > 0:
            time.sleep(min(remaining, 0.2))
            new, missed = self.drain()
            times.extend(new)
            skipped += missed
            if poll is not None:
                poll()
        return times, skipped

    def close(self):
        self.x.xcb_disconnect(self.conn)


def counters(pid):
    proc = Path("/proc") / str(pid)
    render = {}
    for file in (proc / "fdinfo").iterdir():
        try:
            info = dict(
                line.split(":", 1)
                for line in file.read_text().splitlines()
                if ":" in line
            )
        except FileNotFoundError:
            continue
        if "drm-engine-render" not in info:
            continue
        if info["drm-driver"].strip() != "i915":
            raise RuntimeError("Expected i915 render-engine counters")
        # Multiple fds may reference the same DRM client. Never count it twice.
        client = (info["drm-pdev"].strip(), info["drm-client-id"].strip())
        render[client] = int(info["drm-engine-render"].split()[0])
    if not render:
        raise RuntimeError("No per-client i915 render time in /proc/PID/fdinfo")
    if len({key[0] for key in render}) != 1:
        raise RuntimeError("The client used multiple GPUs")
    stat = (proc / "stat").read_text().rsplit(")", 1)[1].split()
    cpu = (int(stat[11]) + int(stat[12])) / os.sysconf("SC_CLK_TCK")
    return time.monotonic_ns(), render, cpu


def xdo(*args):
    result = subprocess.run(
        ["xdotool", *map(str, args)], text=True, capture_output=True, check=False
    )
    if result.returncode and args[0] != "search":
        raise RuntimeError(result.stderr.strip() or f"xdotool {args[0]} failed")
    return result.stdout.strip()


def wait_window(proc):
    for _ in range(150):
        if proc.poll() is not None:
            break
        ids = xdo("search", "--onlyvisible", "--pid", proc.pid).splitlines()
        if ids:
            return int(ids[-1])
        time.sleep(0.1)
    raise RuntimeError(f"Could not find a visible X11 window for pid {proc.pid}")


def measure(proc, args):
    window = wait_window(proc)
    if args.width and args.height:
        xdo("windowsize", window, args.width, args.height)
    events = Present(window)
    try:
        events.observe(args.warmup)
        geometry = dict(
            line.split("=", 1)
            for line in xdo("getwindowgeometry", "--shell", window).splitlines()
        )
        width, height = int(geometry["WIDTH"]), int(geometry["HEIGHT"])
        if args.width and (width != args.width or height != args.height):
            raise RuntimeError(
                f"Expected {args.width}×{args.height}, got {width}×{height}"
            )
        adapter = next(iter(counters(proc.pid)[1]))[0]
        device = Path("/sys/bus/pci/devices") / adapter
        freq = next(device.glob("drm/card*/gt/gt0/rps_cur_freq_mhz"), None)
        clocks = []

        def sample_clock():
            if freq is not None:
                value = int(freq.read_text())
                if value > 0:
                    clocks.append(value)

        events.drain()
        start, before, cpu = counters(proc.pid)
        times, skipped = events.observe(args.seconds, sample_clock)
        end, after, cpu_end = counters(proc.pid)
        if proc.poll() is not None or before.keys() != after.keys() or len(times) < 2:
            raise RuntimeError(
                f"Unstable GPU clients or no frames recorded ({len(times)} frames)"
            )
        elapsed = (end - start) / 1e9
        gpu_ms = sum(after[key] - old for key, old in before.items()) / 1e6
        if gpu_ms <= 0:
            raise RuntimeError("Non-increasing GPU counter")
        intervals = sorted((b - a) / 1000 for a, b in itertools.pairwise(times))
        row = {
            "binary": proc.args[0],
            "pixels": [width, height],
            "adapter": adapter,
            "median_clock_mhz": statistics.median(clocks) if clocks else None,
            "warmup_s": args.warmup,
            "elapsed_s": round(elapsed, 3),
            "frames": len(times),
            "skipped": skipped,
            "fps": round(len(times) / elapsed, 2),
            "median_interval_ms": round(statistics.median(intervals), 3),
            "p95_interval_ms": round(intervals[int(len(intervals) * 0.95)], 3),
            "gpu_busy_pct": round(gpu_ms / (10 * elapsed), 3),
            "gpu_ms_per_present": round(gpu_ms / len(times), 4),
            "cpu_pct": round((cpu_end - cpu) * 100 / elapsed, 2),
        }
        print(json.dumps(row), flush=True)
        if args.shots:
            args.shots.mkdir(exist_ok=True, parents=True)
            subprocess.run(
                [
                    "import",
                    "-window",
                    str(window),
                    args.shots / (Path(proc.args[0]).name + ".png"),
                ],
                check=True,
            )
    finally:
        events.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", nargs="+")
    parser.add_argument("--warmup", type=float, default=65)
    parser.add_argument("--seconds", type=float, default=20)
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--width", type=int)
    parser.add_argument("--height", type=int)
    parser.add_argument("--shots", type=Path)
    parser.add_argument(
        "--replay", type=Path, help="Use with binaries built with --features replay"
    )
    args = parser.parse_args()
    if args.rounds < 1 or args.warmup < 0 or args.seconds <= 0:
        parser.error("Invalid rounds, warmup or seconds")
    if bool(args.width) != bool(args.height):
        parser.error("Set --width and --height together")
    env = dict(
        os.environ, XDG_SESSION_TYPE="x11", WGPU_BACKEND="vulkan", RUST_LOG="warn"
    )
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    if args.replay:
        frames = json.loads(args.replay.read_text())
        if args.warmup + args.seconds + 2 >= len(frames):
            parser.error("Capture too short for this warmup and measurement")
        env["MONITOR_REPLAY"] = str(args.replay.resolve())
    for idx in range(args.rounds):
        for program in args.binaries[::-1] if idx % 2 else args.binaries:
            with subprocess.Popen([program], env=env, stdout=sys.stderr) as proc:
                try:
                    measure(proc, args)
                finally:
                    proc.terminate()
                    try:
                        proc.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        proc.kill()


if __name__ == "__main__":
    main()
