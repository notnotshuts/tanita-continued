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
