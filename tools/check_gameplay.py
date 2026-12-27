"""Optional T22–T24 gameplay test. Requires trusted game data and the Tanita2 extension."""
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

    def check_tube(applied):
        env = world.environment
        game = env.triggers.game
        tube = game.tray.tube3
        items = [name for name, _ in env.tray.tray.objBoard.items]
        if not game.location01.tube3.is_unlocked or not tube.is_taken:
            raise RuntimeError("stool puzzle or pickup missing")
        if tube.is_applied != applied or tube.in_tray == applied or items.count("tube3") != int(not applied):
            raise RuntimeError(f"unexpected tube state: applied={tube.is_applied}, items={items}")
        if applied and world.location.objects["Main"].objects["Tubes"].objects["Tube3"].state != "Stay":
            raise RuntimeError("installed tube is not visible")
        print(f"{mode}/{stage}: tube3 applied={applied}", flush=True)

    def visit_stool():
        click(310, 410)  # stool, with the camera scrolled
        frames(95)
        wait_ready()
        tube = world.location.objects["Main"].objects["Tube3"]
        if tube.state != "Stay_open":
            raise RuntimeError(f"stool puzzle failed: {tube.state}")
        click(round(world.location.position.x + 365), 460)
        frames(35)
        check_tube(False)
        click(round(world.location.position.x + 885), 330)
        frames(75)
        check_location("Location02")
        wait_ready()
        check_tube(False)
        click(60, 700)  # open tray
        frames(15)
        click(212, 690)  # select first item
        click(760, 110)  # fit tube to machine
        frames(65)
        wait_ready()
        check_tube(True)
        # Leave the scripted installation point before saving.
        click(530, 585)
        frames(50)
        wait_ready()

    def check_tube2(taken):
        tube = world.environment.triggers.game.tray.tube2
        items = [name for name, _ in world.environment.tray.tray.objBoard.items]
        if bool(tube.is_taken) != taken or bool(tube.in_tray) != taken or tube.is_applied or items.count("tube2") != int(taken):
            raise RuntimeError(f"unexpected Tube2 state: taken={taken}, items={items}")
        if type(world.location).__name__ == "Location03":
            item = world.location.objects["Main"].objects.get("Item_tube2")
            # Pickup disables the object. On re-entry the script omits it entirely.
            expected = None if stage == "river" else ("Disabled" if taken else "Stay")
            actual = item.state if item is not None else None
            if actual != expected:
                raise RuntimeError(f"expected Tube2 {expected}, got {actual}")
        print(f"{mode}/{stage}: tube2 taken={taken}", flush=True)

    def visit_river():
        wait_ready()
        check_tube2(False)
        click(380, 555)
        frames(65)
        click(80, 560)
        frames(70)
        wait_ready()
        item = world.location.objects["Main"].objects["Item_tube2"]
        click(round(item.absolute_position.x + 54), round(item.absolute_position.y + 49))
        frames(65)
        wait_ready()
        check_tube2(True)
        click(round(world.location.position.x + 290), 515)
        frames(100)
        wait_ready()
        save("Location03")

    def rcenter(obj, name):
        region = obj.objects[name]
        pts = region._world_points(region)
        return (round(sum(p.x for p in pts) / len(pts)), round(sum(p.y for p in pts) / len(pts)))

    def select_item(item_name):
        tray = world.environment.tray.tray
        if tray.objBoard.objects["Positions"].objects["Item1"].absolute_position.x < 0:
            click(60, 700)
            frames(20)
        items = [name for name, _ in tray.objBoard.items]
        idx = items.index(item_name)
        pos = tray.objBoard.objects["Positions"].objects[f"Item{idx+1}"].absolute_position
        click(round(pos.x), round(pos.y))
        frames(5)

    def finish_machine():
        click(round(world.location.position.x + 885), 330)
        frames(95)
        check_location("Location02")
        wait_ready()
        main = world.location.objects["Main"].objects
        tubes = main["Tubes"].objects
        select_item("tube2")
        click(*rcenter(tubes["Tube2"], "Click"))
        frames(75)
        wait_ready()
        click(*rcenter(main["Item_tube1"], "Take"))
        frames(75)
        wait_ready()
        select_item("tube1")
        click(*rcenter(tubes["Tube1"], "Click"))
        frames(75)
        wait_ready()
        click(*rcenter(main["Button"], "Click"))
        frames(120)
        wait_ready()
        click(*rcenter(main["Sweet"], "Click"))
        frames(75)
        wait_ready()
        game = world.environment.triggers.game
        if not (game.tray.tube1.is_applied and game.tray.tube2.is_applied and game.tray.tube3.is_applied and game.tray.sweet.is_taken):
            raise RuntimeError("ventilation puzzle or sweet pickup failed")
        print(f"{mode}/{stage}: tubes 1-3 applied, sweet taken", flush=True)
        save("Location02")

    def wake_ezhik():
        game = world.environment.triggers.game
        if not (game.tray.tube1.is_applied and game.tray.tube2.is_applied and game.tray.tube3.is_applied and game.tray.sweet.is_taken):
            raise RuntimeError("machine/sweet state lost after restart")
        click(*rcenter(world.location.objects["Junctions"].objects["Pass_location00"], "Click"))
        frames(100)
        check_location("Location00")
        wait_ready()
        ez = world.location.objects["Characters"].objects["Characters"].objects["Ezhik"]
        select_item("sweet")
        click(*rcenter(ez, "Click"))
        frames(50)
        objs = world.environment.dialog.objFrame.objects["Buttons"]._Buttons__objects
        fant = next(o for o in objs if type(o).__name__ == "Fant")
        click(*rcenter(fant, "Click"))
        frames(30)
        wait_ready()
        if not game.tray.sweet.is_applied or ez.isStunned():
            raise RuntimeError("Ezhik did not wake up after Fant")
        click(*rcenter(world.location.objects["Junctions"].objects["Pass_location02"], "Click"))
        frames(100)
        check_location("Location02")
        wait_ready()
        if "Ezhik" not in world.location.objects["Characters"].objects["Characters"].objects:
            raise RuntimeError("Ezhik did not follow to Location02")
        click(*rcenter(world.location.objects["Main"].objects["Note"], "Click"))
        frames(120)
        wait_ready()
        if not game.location02.zoom.is_applied:
            raise RuntimeError("Pin note zoom did not activate")
        print(f"{mode}/{stage}: Ezhik awake and Pin note read", flush=True)
        save("Location02")

    def repair_bridge():
        game = world.environment.triggers.game
        if not game.location02.zoom.is_applied:
            raise RuntimeError("Pin note state lost after restart")
        click(*rcenter(world.location.objects["Junctions"].objects["Pass_location01"], "Click"))
        frames(100)
        check_location("Location01")
        wait_ready()
        for _ in range(4):
            if type(world.location).__name__ == "Location03":
                break
            rc = rcenter(world.location.objects["Junctions"].objects["Pass_location03"], "Click")
            click(max(0, min(1020, rc[0])), max(0, min(760, rc[1])))
            frames(85)
            wait_ready()
        check_location("Location03")
        main = world.location.objects["Main"].objects
        bridge, log, rod, beach = main["Bridge"], main["Log"], main["Rod"], main["Beach"]
        click(380, 555)
        frames(65)
        click(80, 560)
        frames(70)
        wait_ready()
        zoom_obj = world.environment.tray.tray.objButtons.objects["Actions"].objects["Zoom"]
        click(*rcenter(zoom_obj, "Click"))
        frames(10)
        click(*rcenter(bridge, "Water"))
        frames(100)
        wait_ready()
        if not game.location03.zoom.is_applied:
            raise RuntimeError("Location03 bridge zoom failed")
        frames(2, 512, 380)
        frames(1, 512, 380, 2)
        frames(5, 512, 380)
        click(*rcenter(beach, "Click"))
        frames(120)
        wait_ready()
        kr = world.location.objects["Characters"].objects["Characters"].objects["Krosh"]
        if rcenter(rod, "Click")[0] < 0:
            frames(30, 20, 380)
        click(*rcenter(rod, "Click"))
        for _ in range(150):
            frames(1)
            if kr.state == "Catch_wait":
                break
        if kr.state != "Catch_wait":
            raise RuntimeError(f"Krosh did not enter Catch_wait: {kr.state}")
        for _ in range(800):
            frames(1)
            if log.state == "Move" and 130 <= log.position.x <= 200:
                click(512, 380)
                frames(120)
                wait_ready()
                break
        if not game.location03.bridge.is_repaired:
            # Wait briefly if the catch animation is still resolving.
            frames(120)
            wait_ready()
        if not game.location03.bridge.is_repaired:
            raise RuntimeError("Location03 bridge was not repaired")
        j04 = world.location.objects["Junctions"].objects["Pass_location04"]
        if not j04.is_active():
            raise RuntimeError("Pass_location04 remained closed after bridge repair")
        click(*rcenter(j04, "Click"))
        frames(120)
        wait_ready()
        check_location("Location04")
        print(f"{mode}/{stage}: bridge repaired, entered Location04", flush=True)

    def return_from_river():
        check_tube2(True)
        for x, y in ((951, 546), (960, 550), (980, 540)):
            click(x, y)
            frames(85)
            wait_ready()
        check_location("Location01")
        check_tube2(True)
        finish_machine()

    def save(location="Location02"):
        saved = position()
        engine.on_keypress(27)
        frames(40)
        settings = world.environment.settings
        slot = settings.params["save_data"][0]
        if slot["current_location.name"] != location or not Path(settings.file).is_file():
            raise RuntimeError(f"missing {location} save")
        checkpoint.write_text(json.dumps(saved))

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
            save()
        else:
            click(300, 725)
            frames(45)
            check_location("Location03" if stage == "river" else "Location02")
            if position() != json.loads(checkpoint.read_text()):
                raise RuntimeError(f"loaded position {position()} differs from {checkpoint.read_text()}")
            if stage == "river":
                return return_from_river()
            if stage == "wake":
                return wake_ezhik()
            if stage == "bridge":
                return repair_bridge()
            if stage == "verify":
                check_tube(True)
            click(650, 370)
            frames(85)
            check_location("Location01")
            wait_ready()
            if stage == "resume":
                visit_stool()
                save()
            else:
                tube = world.location.objects["Main"].objects["Tube3"]
                if tube.state != "Stay_close_empty":
                    raise RuntimeError(f"tube respawned after restart: {tube.state}")
                click(974, 580)
                frames(48)
                click(975, 580)
                frames(50)
                click(965, 480)
                frames(95)
                check_location("Location03")
                visit_river()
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
            for stage in ("start", "resume", "verify", "river", "wake", "bridge"):
                subprocess.run([sys.executable, str(Path(__file__).resolve()), str(root), stage, mode],
                               cwd=profile, env=env, check=True)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[2] in ("start", "resume", "verify", "river", "wake", "bridge") and sys.argv[3] in ("wait", "click"):
        play(sys.argv[1], sys.argv[2], sys.argv[3])
    else:
        main()
