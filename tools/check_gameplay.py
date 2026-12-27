"""Optional T22 smoke test. Requires trusted game data and the Tanita2 extension."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def play(root, stage, mode):
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python"))
    import Tanita2 as t
    import py24

    engine, _ = py24.boot_game(root)
    from Lib.World import _engine as world

    def frames(count, x=512, y=380, buttons=0):
        for _ in range(count):
            t.session.begin_frame()
            engine.on_frame(0.1, False, t.vec2(x, y), buttons)
            t.mix_audio(4800)
            if t.session.stopped:
                raise RuntimeError("unexpected quit")

    def click(x, y):
        frames(2, x, y)
        frames(1, x, y, 1)
        frames(2, x, y)

    def check_location(name):
        actual = type(world.location).__name__
        if actual != name or not t.session.pending_sprites:
            raise RuntimeError(f"expected {name}, got {actual}, sprites={t.session.pending_sprites}")
        print(f"{mode}/{stage}: {name}", flush=True)

    def position():
        actor = world.location.objects["Characters"].objects["Characters"].objects["Krosh"]
        return [actor.position.x, actor.position.y]

    def wait_ready(watch_rolik=False):
        started = False
        for _ in range(900):
            if watch_rolik and not started:
                krosh = world.location.objects["Characters"].objects["Characters"].objects["Krosh"]
                if krosh.sounds["Rolik"].is_playing:
                    started = True
            if world.environment.cursor.cursor.state != "Clock":
                if watch_rolik and not started:
                    raise RuntimeError("Rolik sound never started playing")
                return
            frames(1)
        raise RuntimeError("cursor stayed busy for 90 simulated seconds")

    checkpoint = Path("checkpoint.json")
    try:
        frames(52)
        if stage == "start":
            click(200, 725)
            frames(42)
            engine.on_keypress(27)
            frames(61)
            check_location("Location00")
            if mode == "click":
                click(512, 380)  # advance the opening dialogue
                wait_ready()
            else:
                wait_ready(watch_rolik=True)
                print(f"{mode}/{stage}: Rolik finished", flush=True)
            before = position()
            click(504, 383)
            frames(5)
            if position() == before:
                raise RuntimeError("actor did not move towards the exit")
            frames(65)
            check_location("Location02")
            wait_ready()
            frames(10)
            saved = position()
            engine.on_keypress(27)
            frames(40)
            settings = world.environment.settings
            slot = settings.params["save_data"][0]
            if slot["current_location.name"] != "Location02" or not Path(settings.file).is_file():
                raise RuntimeError("missing Location02 save")
            checkpoint.write_text(json.dumps(saved))
        else:
            click(300, 725)
            frames(45)
            check_location("Location02")
            if position() != json.loads(checkpoint.read_text()):
                raise RuntimeError("loaded position differs from the saved position")
            click(650, 370)
            frames(85)
            check_location("Location01")
            wait_ready()
    finally:
        t._stop_media()
        engine.on_cleanup()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game_dir", type=Path)
    parser.add_argument("--mode", choices=("both", "wait", "click"), default="both")
    args = parser.parse_args()
    root = args.game_dir.resolve()
    modes = ("wait", "click") if args.mode == "both" else (args.mode,)
    # Use separate interpreters and profiles so runs cannot share cached state or saves.
    for mode in modes:
        with tempfile.TemporaryDirectory() as profile:
            env = dict(os.environ, HOME=profile, APPDATA=profile, USERPROFILE=profile)
            for stage in ("start", "resume"):
                subprocess.run([sys.executable, str(Path(__file__).resolve()), str(root), stage, mode],
                               cwd=profile, env=env, check=True)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[2] in ("start", "resume") and sys.argv[3] in ("wait", "click"):
        play(sys.argv[1], sys.argv[2], sys.argv[3])
    else:
        main()
