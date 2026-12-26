import gc
import weakref
import Tanita2 as t
from Core import timer, messages

v = t.vec2(1, 2)
ref = v
v += t.vec2(v)
assert ref == t.vec2(2, 4)
obj = t.AnimatedObject()
region = t.Region()
region.extend([t.vec2(0,0), t.vec2(4,0), t.vec2(0,4)])
obj.position = t.vec2(4,4)
obj.objects["area"] = region
assert region.is_point_inside(t.vec2(5,5))
assert not region.is_point_inside(t.vec2(0,0))
trace = []
obj.states["waiting"] = t.State(None, lambda: trace.append("enter"), link=lambda: "next")
obj.states["next"] = t.State(None, lambda: trace.append("next"))
obj.state = "waiting"
obj.update(0.1)
assert trace == ["enter", "next"]
weak = weakref.ref(obj)
obj._release()
del obj
gc.collect()
assert weak() is None and region.parent is None
s = t.Session()
s.click(t.vec2(310,410))
timer.append(0.5, lambda: s.advance(1))
messages.send("Timer","Pause")
timer.update(1)
assert s.state == "Dark"
messages.send("Timer","Resume")
timer.update(0.5)
assert s.event() == "PickedUp"
s.click(t.vec2(710,170))
s.advance(4)
assert s.state == "Lit"
try:
    s.advance(-1)
except ValueError:
    pass
else:
    raise AssertionError("invalid step accepted")
timer.append(0, lambda: 1/0)
try:
    timer.update(1)
except ZeroDivisionError:
    assert not timer.timers
else:
    raise AssertionError("callback exception lost")

import engine
world = engine.on_init()
actor = t.AnimatedObject()
world.objects["actor"] = actor
actor.add_sequence("wave", "wave", [0,1,2])
actor.states["idle"] = t.State("wave")
actor.state = "idle"
engine.on_frame(0.05, True, v, ())
assert actor.sequences["wave"].frame == 0
engine.on_frame(0.05, False, v, ())
assert actor.sequences["wave"].frame == 1
engine.on_reload()
assert actor.parent is None
engine.on_cleanup()
assert engine.location is None

walk = t.PathFindRegion()
walk.extend([t.vec2(0,0),t.vec2(40,0),t.vec2(40,40),t.vec2(0,40)])
barrier = t.Region()
barrier.extend([t.vec2(14,0),t.vec2(22,0),t.vec2(22,24),t.vec2(14,24)])
walk.block_regions["wall"] = barrier
path = walk.find_path(t.vec2(4,4),t.vec2(36,4))
assert max(p.y for p in path) >= 24
assert all(walk.is_point_inside(p) for p in path)
path.key_points["start"] = t.KeyPoint(0, 40)
path.key_points["end"] = t.KeyPoint(len(path)-1, 40)
target = t.GameObject()
path.relative_movement = False
path.attach(target)
path.update(0.1)
path.stop()
pos = target.position
path.update(1)
assert pos == target.position
path.play()
path.update(20)
assert target.position == t.vec2(36,4) and path.key_points["end"].reached
path.reversed = True
path.attach(target)
path.update(20)
assert target.position == t.vec2(4,4)
path.attach(target)
del target
gc.collect()
path.update(1)
assert not path.is_playing

from Core import Settings
from tempfile import TemporaryDirectory
from pathlib import Path
with TemporaryDirectory() as d:
    name = Path(d) / "settings.json"
    cfg = Settings(name)
    cfg.steady_data["sound_volume"] = 25
    cfg.save()
    assert Settings(name).steady_data["sound_volume"] == 25
    name.write_bytes(b"corrupt")
    try:
        cfg.load()
    except ValueError:
        assert cfg.steady_data["sound_volume"] == 25
    else:
        raise AssertionError("corrupt settings accepted")
log = t._PythonLogger()
log.traceback("line")
assert log.engine_traceback() == "line\n" and not log.engine_traceback()

import Core
root = Path(Core.__file__).resolve().parents[2] / "demo"
zone = t.Region()
zone.load(t.ResourceId(str(root/"lens.rgn"), t.ResourceType.RESOURCE_TYPE_RGN))
assert len(zone) == 4 and zone.is_point_inside(t.vec2(312, 410))
layer = t.LayerImage()
layer.load_image(str(root/"assets/coral.dds"))
assert layer.sequence.bounding_box == t.vec2(4,4)
assert layer.update(0) == bytes([255,0,0,255])*16
layer._release()
assert layer.sequence is None

t.session.begin_frame()
parent = t.GameObject()
parent.position = t.vec2(100, 80)
parent.rotation = 1.57079632679
parent.scale = t.vec2(2, 3)
parent.objects["sprite"] = layer
layer.direct_load_image(root/"assets/coral.dds")
layer.position = t.vec2(5, 10)
parent.update(0)
assert t.session.pending_sprites == 1
assert layer.sequence.is_inside(t.vec2(64,94))
assert not layer.sequence.is_inside(t.vec2(50,94))
layer.sequence.horizontal_flip = True
parent.update(0)
assert layer.sequence.is_inside(t.vec2(64,94))
assert t.session.pending_sprites == 2
t.session.begin_frame()
assert t.session.pending_sprites == 0
anim = t.AnimatedObject()
anim.add_sequence("glint", root/"lens", [0,1,2,3])
anim.states["go"] = t.State("glint")
anim.state = "go"
anim.update(0.05)
assert t.session.pending_sprites == 1 and anim.sequences["glint"].frame == 1
try:
    t.session._draw(b"bad", [4,4], [[0.,0.]]*4, 1.)
except ValueError:
    assert t.session.pending_sprites == 1
else:
    raise AssertionError("unvalidated texture")
