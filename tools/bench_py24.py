"""Measure a Python 2.4 function and optional trusted game scenes, without GPU."""
import argparse
import os
from pathlib import Path
import statistics
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python"))
import py24


def measure(label, step, count, batch=1):
    for _ in range(60):
        step()
    for trial in range(3):
        data = []
        for _ in range(count):
            start = time.perf_counter_ns()
            for _ in range(batch):
                step()
            data.append((time.perf_counter_ns() - start) / batch / 1000)
        data.sort()
        print(f"{label} run={trial+1} p50={statistics.median(data):.3f}us "
              f"p95={data[count*95//100-1]:.3f}us", flush=True)


def game(root):
    import Tanita2 as t
    engine, _ = py24.boot_game(root)
    from Lib.World import _engine as world

    def step(x=512, y=380, pressed=0, dt=1/60):
        t.session.begin_frame()
        engine.on_frame(dt, False, t.vec2(x, y), pressed)
        t.mix_audio(round(48000 * dt))

    def advance(n):
        for _ in range(n):
            step(dt=0.1)

    def scene(name):
        if type(world.location).__name__ != name or not t.session.pending_sprites:
            raise RuntimeError(f"expected {name}")
        measure(name, step, 120)

    try:
        advance(52)
        scene("Launcher")
        for button in (0, 0, 1, 0, 0):
            step(200, 725, button, 0.1)
        advance(42)
        engine.on_keypress(27)
        advance(61)
        for button in (0, 0, 1, 0, 0):
            step(512, 380, button, 0.1)
        advance(40)
        scene("Location00")
    finally:
        t._stop_media()
        engine.on_cleanup()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game_dir", type=Path, nargs="?")
    args = parser.parse_args()
    # return (a / b) + 1, preserving Python 2 integer division
    code = py24.Py24Code(2, 2, 2, 0, bytes([124,0,0,124,1,0,21,100,0,0,23,83]),
                         (1,), (), ("a", "b"), (), (), "bench", "div_add", 1, b"")
    fn = py24.Py24Function(code, {})
    measure("div_add", lambda: fn(5, 2), 100, 1000)
    if fn(5, 2) != 3:
        raise RuntimeError("incorrect division")
    if args.game_dir:
        root = args.game_dir.resolve()
        with tempfile.TemporaryDirectory() as home:
            os.environ.update(HOME=home, USERPROFILE=home, APPDATA=home)
            os.chdir(home)
            game(root)
