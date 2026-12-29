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

import atexit, Core, math, struct, wave, zlib
_demo_tmp = TemporaryDirectory()
atexit.register(_demo_tmp.cleanup)
root = Path(_demo_tmp.name)
_coral = root / "assets" / "coral.dds"
_coral.parent.mkdir(parents=True)
_dds = bytearray(128)
_dds[0:4] = b"DDS "
struct.pack_into("<III", _dds, 4, 124, 528391, 4)
struct.pack_into("<II", _dds, 16, 4, 16)
struct.pack_into("<I", _dds, 36, 3 | (2 << 16))
struct.pack_into("<II", _dds, 76, 32, 4)
_dds[84:88] = b"DXT3"
struct.pack_into("<I", _dds, 108, 0x1000)
_dds.extend(bytes.fromhex("ffffffffffffffff00f8000000000000"))
_coral.write_bytes(bytes(_dds))
_lens = root / "lens"
_lens.mkdir()
def _png_chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
_tiny_png = (
    b"\x89PNG\r\n\x1a\n"
    + _png_chunk(b"IHDR", struct.pack(">IIBBBBB", 2, 2, 8, 6, 0, 0, 0))
    + _png_chunk(b"IDAT", zlib.compress(b"".join(b"\x00" + b"\xff\x00\x00\xff" * 2 for _ in range(2))))
    + _png_chunk(b"IEND", b"")
)
for _i in range(4):
    (_lens / f"{_i}.png").write_bytes(_tiny_png)
with wave.open(str(root / "switch.wav"), "wb") as _w:
    _w.setnchannels(1)
    _w.setsampwidth(2)
    _w.setframerate(48000)
    _w.writeframes(struct.pack("<6000h", *(int(16000 * math.sin(2 * math.pi * 440 * i / 48000)) for i in range(6000))))
zone = t.Region()
_rgn_path = root / "lens.rgn"
_rgn_path.write_bytes(b"RGN0" + struct.pack("<I8f", 4, 280, 380, 344, 380, 344, 444, 280, 444))
zone.load(t.ResourceId(str(_rgn_path), t.ResourceType.RESOURCE_TYPE_RGN))
assert len(zone) == 4 and zone.is_point_inside(t.vec2(312, 410))
layer = t.LayerImage()
layer.load_image(str(_coral))
assert layer.sequence.bounding_box == t.vec2(3,2)
assert len(layer.update(0)) == 16 and layer.sequence._current_image()[4] == 3
assert t._texture(str(_coral))[4] == bytes([255,0,0,255])*16
layer._release()
assert layer.sequence is None

t.session.begin_frame()
parent = t.GameObject()
parent.position = t.vec2(100, 80)
parent.rotation = 90.0
parent.scale = t.vec2(2, 3)
parent.objects["sprite"] = layer
layer.direct_load_image(_coral)
layer.position = t.vec2(5, 10)
parent.update(0)
assert t.session.pending_sprites == 1
assert layer.sequence.is_inside(t.vec2(67,94))
assert not layer.sequence.is_inside(t.vec2(50,94))
layer.sequence.horizontal_flip = True
parent.update(0)
assert layer.sequence.is_inside(t.vec2(67,94))
assert t.session.pending_sprites == 2
t.session.begin_frame()
assert t.session.pending_sprites == 0
anim = t.AnimatedObject()
anim.add_sequence("glint", _lens, [0,1,2,3])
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

# T13: Variable-speed Path kinematics (forward, reversed, mid-flight reverse, zero speed, enable_hack, relative_movement, rotation)
import math
vp = t.Path()
vp.extend([t.vec2(0, 0), t.vec2(10, 0), t.vec2(30, 0)])
vp.key_points["end"] = t.KeyPoint(2, 40)
vp.key_points["start"] = t.KeyPoint(0, 10)
actor_v = t.GameObject()
vp.relative_movement = False
vp.attach(actor_v)
vp.update(2/3)
assert abs(actor_v.position.x - 10) < 1e-4
d1 = actor_v.position.x
vp.update(2/3)
assert abs(actor_v.position.x - 30) < 1e-4 and not vp.is_playing and vp.key_points["end"].reached
assert d1 < 30 - d1

# Frame-rate independence: 10 x 0.1 vs 1 x 1.0
a_step = t.GameObject()
a_bulk = t.GameObject()
vp.reversed = False
vp.attach(a_step)
for _ in range(10):
    vp.update(0.1)
vp.attach(a_bulk)
vp.update(1.0)
assert abs(a_step.position.x - a_bulk.position.x) < 1e-4

# Reversed traversal and rotation flip
vp.relative_rotation = False
vp.reversed = False
vp.attach(actor_v)
vp.update(0.1)
rot_fwd = actor_v.rotation
vp.reversed = True
vp.attach(actor_v)
vp.update(2/3)
assert abs(actor_v.position.x - 10) < 1e-4
assert abs(abs(actor_v.rotation - rot_fwd) - 180.0) < 1e-3
vp.update(2/3)
assert abs(actor_v.position.x - 0) < 1e-4 and vp.key_points["start"].reached and not vp.is_playing

# Mid-flight reversal continuity
vp.reversed = False
vp.attach(actor_v)
vp.update(0.5)
mid_x = actor_v.position.x
vp.reversed = True
assert actor_v.position.x == mid_x
vp.update(0.0)
assert actor_v.position.x == mid_x
vp.update(10.0)
assert abs(actor_v.position.x - 0) < 1e-4 and not vp.is_playing

# Deceleration to 0 and acceleration from 0 with overshoot dt
for v_start, v_end, rev in [(40, 0, False), (0, 40, False), (40, 0, True), (0, 40, True)]:
    zp = t.Path()
    zp.extend([t.vec2(0, 0), t.vec2(20, 0)])
    zp.key_points["s"] = t.KeyPoint(0, v_start)
    zp.key_points["e"] = t.KeyPoint(1, v_end)
    zp.relative_movement = False
    zp.reversed = rev
    zo = t.GameObject()
    zp.attach(zo)
    zp.update(5.0)
    assert not zp.is_playing
    expect_x = 0.0 if rev else 20.0
    assert abs(zo.position.x - expect_x) < 1e-4
    assert (zp.key_points["s"].reached if rev else zp.key_points["e"].reached)

# enable_hack pauses at intermediate vertex
hp = t.Path()
hp.extend([t.vec2(0, 0), t.vec2(10, 0), t.vec2(30, 0)])
hp.key_points["s"] = t.KeyPoint(0, 20)
hp.key_points["m"] = t.KeyPoint(1, 20)
hp.key_points["e"] = t.KeyPoint(2, 20)
hp.relative_movement = False
hp.enable_hack = True
ho = t.GameObject()
hp.attach(ho)
hp.update(5.0)
assert hp.is_playing and hp.key_points["m"].reached and abs(ho.position.x - 10) < 1e-4
hp.update(5.0)
assert not hp.is_playing and hp.key_points["e"].reached and abs(ho.position.x - 30) < 1e-4

# relative_movement = True forward and reversed
rp = t.Path()
rp.extend([t.vec2(10, 5), t.vec2(30, 5)])
rp.key_points["s"] = t.KeyPoint(0, 40)
rp.key_points["e"] = t.KeyPoint(1, 40)
ro = t.GameObject()
ro.position = t.vec2(100, 50)
rp.attach(ro)
rp.update(1.0)
assert abs(ro.position.x - 120) < 1e-4 and abs(ro.position.y - 50) < 1e-4
ro.position = t.vec2(100, 50)
rp.reversed = True
rp.attach(ro)
assert abs(ro.position.x - 120) < 1e-4 and abs(ro.position.y - 50) < 1e-4
rp.update(1.0)
assert abs(ro.position.x - 100) < 1e-4 and abs(ro.position.y - 50) < 1e-4

# T13: Thin obstacles (< 4 px) in PathFindRegion
def _hits_rect(p, x0, x1, y0, y1):
    for a, b in zip(p, p[1:]):
        for k in range(1, 20):
            f = k / 20
            x, y = a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f
            if x0 < x < x1 and y0 < y < y1:
                return True
    return False

def _make_walk():
    w = t.PathFindRegion()
    w.extend([t.vec2(0, 0), t.vec2(40, 0), t.vec2(40, 40), t.vec2(0, 40)])
    return w

def _rect_rgn(x0, y0, x1, y1):
    r = t.Region()
    r.extend([t.vec2(x0, y0), t.vec2(x1, y0), t.vec2(x1, y1), t.vec2(x0, y1)])
    return r

w1 = _make_walk()
w1.block_regions["thin"] = _rect_rgn(18, 0, 19, 24)
p1 = w1.find_path(t.vec2(4, 4), t.vec2(36, 4))
assert len(p1) >= 2 and max(p.y for p in p1) >= 24 and not _hits_rect(p1, 18, 19, 0, 24)

w2 = _make_walk()
w2.block_regions["full"] = _rect_rgn(18, 0, 19, 40)
assert len(w2.find_path(t.vec2(4, 4), t.vec2(36, 4))) == 0

w3 = _make_walk()
w3.block_regions["near"] = _rect_rgn(17.5, 0, 18.5, 24)
p3 = w3.find_path(t.vec2(4, 4), t.vec2(19.5, 4))
assert len(p3) >= 2 and max(p.y for p in p3) >= 24 and not _hits_rect(p3, 17.5, 18.5, 0, 24)

wu = t.PathFindRegion()
wu.extend([
    t.vec2(0, 0), t.vec2(19, 0), t.vec2(19, 24), t.vec2(20, 24),
    t.vec2(20, 0), t.vec2(40, 0), t.vec2(40, 40), t.vec2(0, 40),
])
pu = wu.find_path(t.vec2(4, 4), t.vec2(36, 4))
assert len(pu) >= 2 and max(p.y for p in pu) >= 24 and not _hits_rect(pu, 19, 20, 0, 24)

wd = _make_walk()
diamond = t.Region()
diamond.extend([t.vec2(18, 0), t.vec2(19, 4), t.vec2(18, 8), t.vec2(17, 4)])
wd.block_regions["diamond"] = diamond
pd = wd.find_path(t.vec2(4, 4), t.vec2(36, 4))
assert len(pd) >= 2 and not any(
    diamond.is_point_inside(t.vec2(a.x + (b.x - a.x) * (k / 40), a.y + (b.y - a.y) * (k / 40)))
    for a, b in zip(pd, pd[1:]) for k in range(1, 40)
)

# T15: Archive ResourceId, deduplicated Sequence frames, Region.is_box_intersect, effects, cursor/screenshot, TextRenderObject
pack_dir = Path(Core.__file__).resolve().parents[2] / "crates/resources/tests/data"
t.mount_archive(str(pack_dir))
az = t.Region()
az.load(t.ResourceId("Forest", t.ResourceType.RESOURCE_TYPE_RGN))
assert len(az) == 3 and az[2] == t.vec2(0, 3)
az_num = t.Region()
az_num.load(t.ResourceId(t._hash("Forest"), t.ResourceType.RESOURCE_TYPE_RGN))
assert list(az_num) == list(az)
t.unmount_archive()

assert t.ResourceId(123, t.ResourceType.RESOURCE_TYPE_WAV).path == 123
box_a = _rect_rgn(0, 0, 10, 10)
box_b = _rect_rgn(5, 5, 15, 15)
box_c = _rect_rgn(20, 20, 30, 30)
assert box_a.is_box_intersect(box_b) and not box_a.is_box_intersect(box_c)
assert not t.Region().is_box_intersect(box_a)

eff = t.GameObject()
eff.enable_effect = True
eff.load_effect("glow.fx", "Bright")
eff.set_effect_technique("Soft")
eff.set_effect_float("gain", 0.5)
eff.set_effect_int("mode", 2)
eff.set_effect_vec2("dir", t.vec2(1, 0))
eff.set_effect_vector("tint", (1, 0, 0, 1))
eff.set_effect_matrix("m", (1, 0, 0, 1))
eff.set_effect_sequence("mask", "mask_size", 1, layer.sequence)
assert eff.enable_effect and eff._effect_technique == "Soft" and eff._effect_params["mode"] == 2
assert eff._effect_params["mask"] == ("mask_size", 1, layer.sequence)
eff.set_effect_sequence("mask", layer.sequence)
assert eff._effect_params["mask"] is layer.sequence
eff.begin_update()
eff.end_update()

node_parent = t.GameObject()
node_parent.objects = t.objects_dict_with_nodes(node_parent)
node_parent.objects["child"] = eff
assert eff.parent is node_parent

t.show_cursor(False)
assert not t.session.cursor_visible
t.show_cursor(True)
t.setCursorAcceleration(1.5)
assert abs(t.session.cursor_acceleration - 1.5) < 1e-6
t.save_screenshot("shot.png")
assert t.session.screenshot_request == "shot.png"

dup_anim = t.AnimatedObject()
dup_anim.add_sound_sequence("s", root / "lens", [0, 0, 1, 1], {1: root / "switch.wav"})
assert dup_anim.sequences["s"]._images[0][2] is dup_anim.sequences["s"]._images[1][2]
assert 1 in dup_anim.sequences["s"]._frame_sounds

t.session.begin_frame()
txt = t.TextRenderObject()
metrics = [0] * 256
metrics[ord("A")] = 10
metrics[ord("B")] = 12
with TemporaryDirectory() as fd:
    fdir = Path(fd)
    raw = (root / "assets/coral.dds").read_bytes()
    (fdir / f"{ord('A')}.dds").write_bytes(raw)
    (fdir / f"{ord('B')}.dds").write_bytes(raw)
    txt.loadFont(fdir, metrics)
    txt.setText("AB")
    txt.setTextWidth(24)
    txt.enableCenterAlign()
    txt.update(0)
    assert txt.sequence is not None and t.session.pending_sprites == 2
    txt.disableCenterAlign()
    t._text_viewport = (20, 10)
    txt.setText("A" * 5000)
    for x, y, expected in ((0, 0, 2), (-1, 0, 3), (0, 10, 0), (20, 0, 0), (19, -1, 1)):
        txt.position = t.vec2(x, y)
        t.session.begin_frame()
        txt.update(0)
        assert t.session.pending_sprites == expected
    txt.setText("A\0B")
    txt.position = t.vec2(1, 1)
    t.session.begin_frame()
    txt.update(0)
    assert t.session.pending_sprites == 1 and txt.sequence.is_inside(t.vec2(2, 2))
    t._text_viewport = None
    txt2 = t.TextObject()
    txt2.loadFont(fdir, metrics)
    txt2.setText("AB")
    txt._release()
    assert txt.sequence is None and len(txt2._glyphs) == 2
    txt3 = t.TextObject()
    txt3.loadFont(fdir, metrics)
    txt3.setText(b"AB\0CD")
    t.session.begin_frame()
    txt2.update(0)
    txt3.update(0)
    assert t.session.pending_sprites == 4 and len(txt3._glyphs) == 2
    txt2._release()
    txt3._release()

# T16: Core modules (Point, Regions, Cursor, Location) and layered sprite submission
pt = Core.Point()
assert abs(pt.distance(t.vec2(0, 0), t.vec2(3, 4)) - 5.0) < 1e-6
cur = Core.Cursor()
cur.position = t.vec2(5, 5)
r_hot = Core.Region()
r_hot.extend([t.vec2(0, 0), t.vec2(10, 0), t.vec2(10, 10), t.vec2(0, 10)])
r_hot.set_cursor(Core.CURSOR_TAKE)
cur.append(r_hot, priority=1)
cur.process(clicked=(True, False, False))
assert r_hot.over and r_hot.enter and r_hot.click and cur.state == Core.CURSOR_TAKE
cur.position = t.vec2(50, 50)
cur.process()
assert not r_hot.over and r_hot.exit and cur.state == Core.CURSOR_NORMAL
loc = Core.Location()
loc.on_message("Disable")
loc.on_message("Enable")
wk = Core.WalkRegion()
wk.extend([t.vec2(0, 0), t.vec2(40, 0), t.vec2(40, 40), t.vec2(0, 40)])
blk = Core.BlockRegion()
blk.disable()
assert not blk.is_active
blk.enable()
assert blk.is_active and str(id(blk)) in wk.block_regions
t.session.begin_frame()
t.session._draw(bytes([255, 0, 0, 255]) * 4, (2, 2), [(0., 0.), (2., 0.), (2., 2.), (0., 2.)], 1., 10)
assert t.session.pending_sprites == 1

# T20: Clean-room Python 2.4 marshal loader and bytecode VM
import struct as _st
import py24

def _m_bytes(s):
    b = s.encode("cp1251")
    return b"s" + _st.pack("<I", len(b)) + b

def _m_tuple(items):
    return b"(" + _st.pack("<I", len(items)) + b"".join(items)

def _m_code(code, consts=(), names=(), varnames=(), freevars=(), cellvars=(), argcount=0, flags=0, name="f"):
    return (
        b"c" + _st.pack("<iiii", argcount, len(varnames), 8, flags)
        + b"s" + _st.pack("<I", len(code)) + code
        + _m_tuple(consts) + _m_tuple([_m_bytes(x) for x in names])
        + _m_tuple([_m_bytes(x) for x in varnames])
        + _m_tuple([_m_bytes(x) for x in freevars])
        + _m_tuple([_m_bytes(x) for x in cellvars])
        + _m_bytes("t.py") + _m_bytes(name) + _st.pack("<i", 1) + b"s" + _st.pack("<I", 0)
    )

_op = lambda o, a=None: bytes([o]) if a is None else bytes([o, a & 255, (a >> 8) & 255])
_mi = lambda v: b"i" + _st.pack("<i", v)

_c_div = _m_code(
    _op(124, 0) + _op(124, 1) + _op(21) + _op(100, 1) + _op(23) + _op(83),
    consts=(b"N", _mi(1)), varnames=("a", "b"), argcount=2, name="div_add",
)
_fn_div = py24.Py24Function(py24.loads_marshal_24(_c_div), {}, defaults=(2,))
assert _fn_div(5) == 3 and _fn_div(5, 2) == 3

_c_inner = _m_code(
    _op(136, 0) + _op(124, 0) + _op(23) + _op(83),
    consts=(b"N",), varnames=("y",), freevars=("x",), argcount=1, name="addx",
)
_c_outer = _m_code(
    _op(135, 0) + _op(100, 1) + _op(134, 0) + _op(83),
    consts=(b"N", _c_inner), varnames=("x",), cellvars=("x",), argcount=1, name="mk",
)
assert py24.Py24Function(py24.loads_marshal_24(_c_outer), {})(10)(5) == 15

_loop_body = (
    _op(93, 21) + _op(125, 1) + _op(124, 1) + _op(100, 1) + _op(106, 4)
    + _op(111, 2) + _op(1) + _op(80) + _op(1) + _op(113, 7) + _op(87) + _op(124, 1) + _op(83)
)
_c_loop = _m_code(
    _op(120, 29) + _op(124, 0) + _op(68) + _loop_body,
    consts=(b"N", _mi(2)), varnames=("seq", "x"), argcount=1, name="first_gt2",
)
assert py24.Py24Function(py24.loads_marshal_24(_c_loop), {})([1, 2, 3, 4]) == 3

_c_gen = _m_code(
    _op(124, 0) + _op(86) + _op(124, 0) + _op(100, 1) + _op(23) + _op(86) + _op(100, 0) + _op(83),
    consts=(b"N", _mi(1)), varnames=("x",), argcount=1, flags=0x20, name="gen2",
)
assert list(py24.Py24Function(py24.loads_marshal_24(_c_gen), {})(7)) == [7, 8]

_c_env = _m_code(
    _op(116, 0) + _op(100, 1) + _op(131, 1)
    + _op(124, 1) + _op(105, 1) + _op(100, 2) + _op(131, 1)
    + _op(111, 20) + _op(1) + _op(116, 2) + _op(124, 1) + _op(105, 3) + _op(131, 0) + _op(131, 1) + _op(100, 3) + _op(25)
    + _op(23) + _op(83),
    consts=(b"N", _m_bytes("G + x"), _m_bytes("a"), _mi(0)),
    names=("eval", "has_key", "list", "itervalues"), varnames=("x", "d"), argcount=2, name="env_eval",
)
assert py24.Py24Function(py24.loads_marshal_24(_c_env), {"G": 100})(5, {"a": 7}) == 112
assert py24._py2_ord(py24._py2_chr(192)) == 192 and py24._py2_chr(192) == "А"
_c_jif = _m_code(
    _op(124, 0) + _op(111, 4) + _op(1) + _op(100, 1) + _op(83),
    consts=(b"N", _mi(99)), varnames=("v",), argcount=1, name="jif",
)
_fn_jif = py24.Py24Function(py24.loads_marshal_24(_c_jif), {})
assert _fn_jif(0) == 0 and _fn_jif(1) == 99
_c_for_ret = _m_code(
    _op(120, 30) + _op(124, 0) + _op(68) + _op(93, 18) + _op(125, 1)
    + _op(124, 1) + _op(111, 5) + _op(1) + _op(124, 1) + _op(83)
    + _op(1) + _op(113, 7) + _op(87) + _op(100, 0) + _op(83),
    consts=(b"N",), varnames=("items", "x"), argcount=1, name="for_ret",
)
_fn_for_ret = py24.Py24Function(py24.loads_marshal_24(_c_for_ret), {})
_c_for_brk = _m_code(
    _op(120, 27) + _op(124, 0) + _op(68) + _op(93, 15) + _op(125, 1)
    + _op(124, 1) + _op(111, 2) + _op(1) + _op(80)
    + _op(1) + _op(113, 7) + _op(87) + _op(100, 0) + _op(83)
    + _op(124, 1) + _op(83),
    consts=(b"N",), varnames=("items", "x"), argcount=1, name="for_brk",
)
_fn_for_brk = py24.Py24Function(py24.loads_marshal_24(_c_for_brk), {})
for _i in range(10):
    assert _fn_for_ret([0, 0, 7, 9]) == 7 and _fn_for_ret([0, 0]) is None
    assert _fn_for_brk([0, 0, 5, 9]) == 5 and _fn_for_brk([0, 0]) is None
assert _fn_for_ret._compiled is not None and _fn_for_brk._compiled is not None


# Compare cold and compiled functions, including Python 2 stack and frame semantics.
_hot_env = py24.Py24Function(py24.loads_marshal_24(_c_env), {"G": 100})
_cold_loop = py24.Py24Function(py24.loads_marshal_24(_c_loop), {})
for _i in range(25):
    assert _fn_jif(0) == 0 and _fn_jif(1) == 99
    assert _fn_div(-5, 2) == -2
    assert _hot_env(5, {"a": 7}) == 112
    assert _cold_loop([1, 2, 3, 4]) == 3
assert all(f._compiled is not None for f in (_fn_div, _fn_jif, _cold_loop))
assert _hot_env._compiled is None and _hot_env._needs_frame
_hot_env.__globals__["G"] = 200
assert _hot_env(5, {"a": 7}) == 212
assert _fn_div(a=5) == 3
try:
    _fn_div(3, 0)
except ZeroDivisionError:
    assert not py24._FRAME_STACK
else:
    raise AssertionError("compiled division swallowed an exception")

# T21. Reordering must preserve key/object associations and avoid reconstruction.
class Child(t.GameObject):
    def construct(self):
        assert self.name not in self.parent.objects
        self.constructed_as = self.name

tree, other = t.Layer(), t.Layer()
a, b = Child(), Child()
tree.objects["a"] = a
tree.objects["b"] = b
snapshot = py24._py2_dict_attr(tree.objects, "iteritems")()
tree.objects.swap("a", "b")
assert snapshot == [("a", a), ("b", b)]
assert list(tree.objects.items()) == [("b", b), ("a", a)]
tree.objects.push_front("a", a)
assert list(tree.objects.values()) == [a, b]
other.objects["moved"] = a
del tree.objects["a"]
assert a.parent is other and a.constructed_as == "a"

def remove_self(dt):
    del tree.objects["b"]
    assert b.parent is tree

b.update = remove_self
tree.update(0)
assert b.parent is None

anim = t.AnimatedObject()
anim.add_sequence("s", root / "lens", [0, 1, 2])
anim.states["go"] = t.State("s")
anim.state = "go"
seq = anim.sequences["s"]
seq.frame = 1
anim.state = "go"
anim.state = ""
assert seq.frame == 1
anim.states["go"].link = None
anim.states["go"].on_update = None
t.session.begin_frame()
anim.is_inside_zregion = True
anim.update(0.05)
assert not anim.is_inside_zregion and seq.frame == 1 and not t.session.pending_sprites
seq.visible = False
seq.play()
anim.update(0.05)
assert seq.frame == 2 and not t.session.pending_sprites
seq.visible, seq.opacity = True, 0
anim.update(0)
assert not t.session.pending_sprites

py24._install_py2_shims()
from weakmethod import WeakMethod
local_session = t.Session()
WeakMethod(local_session.quit_game)()
assert local_session.stopped

from tempfile import TemporaryDirectory
_config_code = _m_code(
    _op(124, 0) + _op(124, 1) + _op(124, 1) + _op(85) + _op(124, 1) + _op(83),
    varnames=("file", "env"), argcount=2,
)
with TemporaryDirectory() as tmp:
    config = Path(tmp) / "config.info"
    config.write_text("width = 1024\nwindowed = false # comment\n")
    with config.open() as stream:
        values = py24.Py24Function(py24.loads_marshal_24(_config_code), {})(stream, {})
        assert values == {"width": 1024, "windowed": False}

# T22: a newly-created story flag is false until its event occurs.
Flag = py24._py2_build_class("Flag", (), {"__nonzero__": lambda self: self.value})
flag = Flag()
flag.value = 0
assert not flag
flag.value = 2
assert flag
flag.value = "bad"
try:
    bool(flag)
except TypeError:
    pass
else:
    raise AssertionError("invalid __nonzero__ result accepted")


class ScriptMixin(t.GameObject):
    def __init__(self):
        raise AssertionError("unexpected script constructor")


class MixedActor(t.AnimatedObject, ScriptMixin):
    pass


walker = MixedActor()
walker.position = t.vec2(4, 4)
footprint = _rect_rgn(-3, -3, 3, 3)
walker.objects["footprint"] = footprint
floor = _make_walk()
floor.block_regions["actor"] = footprint
assert not floor.is_point_inside(walker.position)
route = floor.find_path(walker.position, t.vec2(36, 4))
assert list(route) == [walker.position, t.vec2(36, 4)]
assert route.__iter__()[1:] == [t.vec2(36, 4)]
assert next(iter(route)) == walker.position

# Region keys must survive edits, and distinct nodes with equal points must coexist.
other_footprint = _rect_rgn(-3, -3, 3, 3)
registered = {footprint, other_footprint}
footprint[0] = t.vec2(-4, -4)
assert len(registered) == 2 and footprint in registered
floor.block_regions["wall"] = _rect_rgn(17, 0, 19, 40)
assert not floor.find_path(walker.position, t.vec2(36, 4))
floor.block_regions["wall"] = _rect_rgn(17, 0, 19, 12)
route = floor.find_path(walker.position, t.vec2(18, 8))
assert route and route[-1].x < 17 and route[-1].y == 8
assert not _hits_rect(route, 17, 19, 0, 12)
route = floor.find_path(walker.position, t.vec2(8, 70))
assert route and route[-1].x == 8 and 39 <= route[-1].y < 40
floor.block_regions["static"] = _rect_rgn(0, 0, 8, 8)
escape = floor.find_path(walker.position, t.vec2(10, 4))
assert len(escape) >= 2 and escape[0] == walker.position and escape[-1] == t.vec2(10, 4)
assert all(floor.is_point_inside(p) for p in list(escape)[1:])
assert not _hits_rect(list(escape)[1:], 0, 8, 0, 8)

narrow = _make_walk()
narrow.block_regions["north"] = _rect_rgn(16, 0, 24, 17)
narrow.block_regions["south"] = _rect_rgn(16, 18, 24, 40)
for start, end in [(4, 36), (36, 4)]:
    path = narrow.find_path(t.vec2(start, 4), t.vec2(end, 4))
    assert len(path) >= 4 and path[-1] == t.vec2(end, 4)
    assert not _hits_rect(path, 16, 24, 0, 17)
    assert not _hits_rect(path, 16, 24, 18, 40)
narrow.block_regions["seal"] = _rect_rgn(19, 16, 20, 19)
assert not narrow.find_path(t.vec2(4, 4), t.vec2(36, 4))

overlap = _make_walk()
overlap.block_regions["one"] = _rect_rgn(1, 1, 10, 10)
overlap.block_regions["two"] = _rect_rgn(2, 1, 14, 11)
overlap.block_regions["wall"] = _rect_rgn(0.5, 0, 1.5, 40)
exit_path = overlap.find_path(t.vec2(3, 5), t.vec2(38, 5))
assert len(exit_path) >= 2 and exit_path[0] == t.vec2(3, 5) and exit_path[-1] == t.vec2(38, 5)
assert all(overlap.is_point_inside(p) for p in list(exit_path)[1:])
assert not _hits_rect(exit_path, 0.5, 1.5, 0, 40)
overlap.block_regions["all"] = _rect_rgn(0, 0, 40, 40)
assert not overlap.find_path(t.vec2(3, 5), t.vec2(38, 5))

# T22: tuple-of-pairs sound sequences trigger frame 0 even when animation steps past or ends.
s_anim = t.AnimatedObject()
s_anim.add_sound("voice", str(root / "switch.wav"))
s_anim.add_sound_sequence("say", root / "lens", (0,), ((0, "voice"),))
s_anim.states["say"] = t.State("say")
s_anim.state = "say"
s_anim.update(0.1)
voice = s_anim.sounds["voice"]
assert s_anim.sequences["say"].is_over and voice.is_playing and not voice.is_over
voice.prolonged = True
t.mix_audio(voice.frames)
assert voice.is_over and not voice.is_playing

# Python 2 classic mixins implicitly acquire object on the Python 3 host.
Mixin = py24._py2_build_class("Mixin", (), {"answer": lambda self: 42})
Combined = py24._py2_build_class("Combined", (object, Mixin), {})
assert Combined().answer() == 42

# Screen-space start and goal, route in the scrolling layer's coordinates.
layer = t.GameObject()
layer.position = t.vec2(-249, 30)
layer.scale = t.vec2(2, 1)
scroll_floor = _make_walk()
scroll_floor.position = t.vec2(5, 6)
layer.objects["floor"] = scroll_floor
start, goal = t.vec2(-231, 40), t.vec2(-167, 40)
assert list(scroll_floor.find_path(start, goal)) == [t.vec2(9, 10), t.vec2(41, 10)]
layer.objects["wall"] = wall = _rect_rgn(22, 6, 24, 24)
scroll_floor.block_regions["wall"] = wall
detour = scroll_floor.find_path(start, goal)
assert len(detour) > 2 and detour[0] == t.vec2(9, 10) and detour[-1] == t.vec2(41, 10)
assert not _hits_rect(detour, 22, 24, 6, 24)

# Exercise the large-animation fallback with a tiny decoded image budget.
from unittest.mock import patch

def sample_texture(session, directory, index, kind):
    return 2, 1, 1, 1, 0, bytes([index]) * 8, False

with patch.object(t, "_ARCHIVE_IMAGE_LIMIT", 8), patch.object(
    t, "_archive_texture_hd", side_effect=sample_texture
) as decode:
    clip = t.Sequence("sample", [0, 1, 1, 2])
    clip.load_archive(t.ResourceId(1, 1))
    assert clip.bounding_box == t.vec2(1, 1) and decode.call_count == 2
    assert clip._images[1] is clip._images[2] and decode.call_count == 3
    assert clip._images[3][2] == bytes([2]) * 8
    assert clip._images[0][2] == bytes(8) and decode.call_count == 5

# Restore dotted-only saves after spawn. Leave explicit legacy handlers alone.
from types import SimpleNamespace
actors = SimpleNamespace(active_character=t.GameObject(), second_character=t.GameObject())
py24._restore_positions(actors, {
    "active_character.position": (21, 12),
    "second_character.position": (34, 56),
}, t)
assert actors.active_character.position == t.vec2(21, 12)
assert actors.second_character.position == t.vec2(34, 56)
py24._restore_positions(actors, {
    "active_character": True, "active_character.position": (0, 0)
}, t)
assert actors.active_character.position == t.vec2(21, 12)

# All native-style fields are writable via class descriptors and instance access.
_fields = {
    t.State: "sequence on_enter on_update on_exit link",
    t.GameObject: "objects sounds position scale rotation",
    t.AnimatedObject: "sequences states is_inside_zregion",
    t.Sequence: "position bounding_box fps looped reversed vertical_flip horizontal_flip is_playing is_over",
    t.KeyPoint: "index speed",
    t.Path: "enable_hack affect_position affect_rotation relative_movement relative_rotation",
    t.LayerImage: "sequence",
    t.PathFindRegion: "block_regions",
}
for _cls, _names in _fields.items():
    _args = {t.Sequence: ("field", 2), t.State: (None,)}.get(_cls, ())
    _left, _right = _cls(*_args), _cls(*_args)
    for _name in _names.split():
        _field = getattr(_cls, _name)
        _before = getattr(_right, _name)
        _original = getattr(_left, _name)
        assert _field.__get__(_left) is _original
        _marker = object()
        _field.__set__(_left, _marker)
        assert getattr(_left, _name) is _marker and getattr(_right, _name) is _before
        setattr(_left, _name, _original)
        assert _field.__get__(_left) is _original
_sl, _sr = t.Sequence("f", 2), t.Sequence("f", 2)
t.Sequence.frame.__set__(_sl, 1)
assert _sl.frame == 1 and _sr.frame == 0 and not _sl.is_playing

# Batch transforms preserve each parent step, including changes within one frame.
_root, _leaf = t.GameObject(), t.Region()
_root.objects["leaf"] = _leaf
_leaf.extend([t.vec2(1, 3), t.vec2(-5, 6), t.vec2(17, 0)])
_leaf.scale = t.vec2(-0.25, 3)
_leaf.rotation = 42.0
for _angle in (0, 23.0, -11.5):
    _root.position.x += 11
    _root.rotation = _angle
    assert _leaf._world_points(_leaf) == [_leaf._world(p) for p in _leaf]

# Upstream degrees normalization for absolute_rotation and ZRegion quad refresh.
_rot_a = t.GameObject()
_rot_b = t.GameObject()
_rot_a.objects["b"] = _rot_b
_rot_a.rotation = 30.0
_rot_b.rotation = -45.0
assert abs(_rot_b.absolute_rotation - 345.0) < 1e-3
_zanim = t.AnimatedObject()
_zseq = t.Sequence("z", 1)
_zseq.bounding_box = t.vec2(10, 20)
_zanim.sequences["s"] = _zseq
_zanim.states["s"] = t.State("s")
_zanim.state = "s"
_zanim.position = t.vec2(100, 50)
_zanim.is_inside_zregion = True
_zanim.update(0)
assert _zseq.is_inside(t.vec2(105, 60)) and not _zanim.is_inside_zregion

# VM03: compiled loop, subscript, tuple/list/map, default args, and eval fallback.
import types as _types
def _vm_loop_src(n, mult=2):
    d = {}
    out = []
    for i in range(n):
        if i == 1:
            continue
        if i == 4:
            break
        d[i] = i * mult
        out.append((i, d[i]))
    return out
_vm_loop_py24 = py24.Py24Code(
    2, 5, 6, 0,
    bytes([
        104, 0, 0, 125, 2, 0,          # 0..6   d = {}
        103, 0, 0, 125, 3, 0,          # 6..12  out = []
        120, 89, 0,                    # 12..15 SETUP_LOOP -> 104
        116, 0, 0, 124, 0, 0, 131, 1, 0, 68,  # 15..25 iter(range(n))
        93, 75, 0,                     # 25..28 FOR_ITER -> 103
        125, 4, 0,                     # 28..31 i = next
        124, 4, 0, 100, 0, 0, 106, 2, 0, 111, 4, 0, 1, 113, 25, 0, 1,  # 31..48 if i == 1: continue
        124, 4, 0, 100, 1, 0, 106, 2, 0, 111, 2, 0, 1, 80, 1,          # 48..63 if i == 4: break
        124, 4, 0, 124, 1, 0, 20, 124, 2, 0, 124, 4, 0, 60,            # 63..77 d[i] = i * mult
        124, 3, 0, 105, 1, 0, 124, 4, 0, 124, 2, 0, 124, 4, 0, 25, 102, 2, 0, 131, 1, 0, 1,  # 77..100 out.append((i, d[i]))
        113, 25, 0,                    # 100..103 JUMP_ABSOLUTE -> 25
        87,                            # 103..104 POP_BLOCK
        124, 3, 0, 83,                 # 104..108 return out
    ]),
    (1, 4), ("range", "append"), ("n", "mult", "d", "out", "i"), (), (), "t", "vm_loop", 1, b"",
)
_vm_fn = py24.Py24Function(_vm_loop_py24, {"range": range}, (2,))
for _ in range(10):
    assert _vm_fn(6) == [(0, 0), (2, 4), (3, 6)]
assert _vm_fn._compiled is not None
assert _vm_fn(3, 5) == [(0, 0), (2, 10)]
_vm_eval_code = py24.Py24Code(
    1, 1, 2, 0,
    bytes([116, 0, 0, 100, 0, 0, 131, 1, 0, 83]),
    ("x + 1",), ("eval",), ("x",), (), (), "t", "vm_eval", 1, b"",
)
_vm_eval_fn = py24.Py24Function(_vm_eval_code, {})
for _ in range(10):
    assert _vm_eval_fn(41) == 42
assert _vm_eval_fn._compiled is None and _vm_eval_fn._needs_frame

_dyn_parent = t.AnimatedObject()
_dyn_parent.position = t.vec2(180, 10)
_dyn_parent.rotation = 90
_dyn_orphan = t.AnimatedObject()
_dyn_orphan.position = t.vec2(20, 0)
_dyn_reg = t.Region()
_dyn_reg.points = [t.vec2(0, 0), t.vec2(10, 0)]
_dyn_orphan.objects["Click"] = _dyn_reg
assert _dyn_orphan.parent is None
_dyn_seen = {}
def _dyn_orphan_upd(_dt):
    _dyn_seen["pos"] = _dyn_orphan.absolute_position
    _dyn_seen["pts"] = _dyn_reg._world_points(_dyn_reg.points)
_dyn_orphan.states["S"] = t.State(None, on_update=_dyn_orphan_upd)
_dyn_orphan.state = "S"
_dyn_parent.states["S"] = t.State(None, on_update=lambda dt: _dyn_orphan.update(dt))
_dyn_parent.state = "S"
_dyn_parent.update(0.016)
assert round(_dyn_seen["pos"].x) == 180 and round(_dyn_seen["pos"].y) == 30
assert round(_dyn_seen["pts"][1].x) == 180 and round(_dyn_seen["pts"][1].y) == 40
assert not t._UPDATE_STACK
_dyn_orphan.update(0.016)
assert round(_dyn_seen["pos"].x) == 20 and round(_dyn_seen["pos"].y) == 0
assert round(_dyn_seen["pts"][1].x) == 30 and round(_dyn_seen["pts"][1].y) == 0
assert not t._UPDATE_STACK

t._ARCHIVE_CACHE.clear()
t._ARCHIVE_CACHE.put((9, 0, 1), (1, 1, b"abcd", 1), 8)
t._ARCHIVE_CACHE.put((9, 1, 1), (1, 1, b"efgh", 2), 8)
assert t._ARCHIVE_CACHE.used_bytes == 8 and t._ARCHIVE_CACHE.get((9, 0, 1)) is not None
t._ARCHIVE_CACHE.put((9, 2, 1), (1, 1, b"ijkl", 3), 8)
assert t._ARCHIVE_CACHE.get((9, 1, 1)) is None and t._ARCHIVE_CACHE.get((9, 0, 1)) is not None
t.unmount_archive()
assert t._ARCHIVE_CACHE.used_bytes == 0
t.session.begin_frame()
t.session._draw(bytes([1, 2, 3, 255]), (1, 1), [(0., 0.), (1., 0.), (1., 1.), (0., 1.)], 1., 0, False, 42)
assert t.session.pending_sprites == 1

_vm_raise_code = py24.Py24Code(
    1, 1, 2, 0,
    bytes([124, 0, 0, 111, 10, 0, 1, 116, 0, 0, 100, 0, 0, 130, 2, 0, 1, 124, 0, 0, 83]),
    ("boom",), ("ValueError",), ("flag",), (), (), "t", "vm_raise", 1, b"",
)
_vm_raise_fn = py24.Py24Function(_vm_raise_code, {"ValueError": ValueError})
for _ in range(8):
    assert _vm_raise_fn(False) is False
assert _vm_raise_fn._compiled is not None
try:
    _vm_raise_fn(True)
    raise AssertionError("expected ValueError")
except ValueError as err:
    assert str(err) == "boom"

_l_walk = t.PathFindRegion()
_l_walk.extend([t.vec2(0, 0), t.vec2(20, 0), t.vec2(20, 20), t.vec2(60, 20), t.vec2(60, 60), t.vec2(0, 60)])
_l_path = list(_l_walk.find_path(t.vec2(10, 40), t.vec2(80, -10)))
assert _l_path and round(_l_path[-1].y) == 40 and round(_l_path[-1].x) == 60
_trap_walk = t.PathFindRegion()
_trap_walk.extend([t.vec2(0, 0), t.vec2(60, 0), t.vec2(60, 40), t.vec2(0, 40)])
_trap_walk.block_regions["b"] = _rect_rgn(10, 10, 20, 20)
_esc = list(_trap_walk.find_path(t.vec2(15, 15), t.vec2(50, 15)))
assert len(_esc) >= 2 and _esc[0] == t.vec2(15, 15) and _esc[-1] == t.vec2(50, 15)
assert all(not _trap_walk.block_regions["b"].is_point_inside(p) for p in _esc[1:])
assert all(int(q.x - p.x) != 0 or int(q.y - p.y) != 0 for p, q in zip(_esc, _esc[1:]))
_trap_walk.block_regions["seal"] = _rect_rgn(25, 0, 26, 40)
_sealed_esc = list(_trap_walk.find_path(t.vec2(15, 15), t.vec2(50, 15)))
assert len(_sealed_esc) == 2 and _sealed_esc[0] == t.vec2(15, 15) and not _trap_walk.block_regions["b"].is_point_inside(_sealed_esc[-1])
del _trap_walk.block_regions["seal"]
_shallow_trap = list(_trap_walk.find_path(t.vec2(19.5, 15), t.vec2(50, 15)))
assert len(_shallow_trap) >= 2 and _shallow_trap[0] == t.vec2(19.5, 15) and _shallow_trap[-1] == t.vec2(50, 15) and not _hits_rect(_shallow_trap[1:], 10, 20, 10, 20)
assert all(int(q.x - p.x) != 0 or int(q.y - p.y) != 0 for p, q in zip(_shallow_trap, _shallow_trap[1:]))
_shallow_corner = list(_trap_walk.find_path(t.vec2(10.2, 15), t.vec2(50, 15)))
assert len(_shallow_corner) >= 3 and _shallow_corner[0] == t.vec2(10.2, 15) and _shallow_corner[-1] == t.vec2(50, 15)
assert all(int(q.x - p.x) != 0 or int(q.y - p.y) != 0 for p, q in zip(_shallow_corner, _shallow_corner[1:]))
_gap_walk = t.PathFindRegion()
_gap_walk.extend([t.vec2(0, 0), t.vec2(60, 0), t.vec2(60, 40), t.vec2(0, 40)])
_gap_walk.block_regions["top"] = _rect_rgn(20, 0, 26, 19)
_gap_walk.block_regions["bot"] = _rect_rgn(20, 21, 26, 40)
_gap = list(_gap_walk.find_path(t.vec2(5, 20), t.vec2(55, 20)))
assert len(_gap) >= 2 and _gap[0] == t.vec2(5, 20) and _gap[-1] == t.vec2(55, 20)

# py24: PRINT_ITEM_TO/PRINT_NEWLINE_TO/PRINT_EXPR/STOP_CODE, try/finally unwinding, shims.
import io as _io_test, sys as _sys_test, tempfile as _tf_test
py24._install_py2_shims()
import StringIO as _sio_mod, cStringIO as _csio_mod, types as _types_mod
assert _sio_mod.StringIO is _io_test.StringIO and _csio_mod.StringIO is _io_test.StringIO
assert hasattr(_types_mod, "StringTypes") and hasattr(_types_mod, "ClassType")
assert py24._PY2_BUILTINS["apply"](lambda a, b, c=0: a + b + c, (1, 2), {"c": 3}) == 6
assert py24._PY2_BUILTINS["reduce"](lambda a, b: a + b, [1, 2, 3, 4]) == 10
_buf_io = _io_test.StringIO()
py24._exec_code(
    py24.Py24Code(
        0, 0, 4, 0,
        bytes([100, 0, 0, 116, 0, 0, 73, 116, 0, 0, 74, 100, 1, 0, 70, 0]),
        ("hi", 7), ("buf",), (), (), (), "t", "vm_print_stop", 1, b"",
    ),
    {"buf": _buf_io}, {},
)
assert "hi" in _buf_io.getvalue()
_tf_log = []
_tf_ret = py24._exec_code(
    py24.Py24Code(
        0, 0, 4, 0,
        bytes([
            122, 8, 0,          # 0..3   SETUP_FINALLY -> 11
            100, 0, 0, 83,      # 3..7   return 99
            87, 100, 1, 0,      # 7..11  POP_BLOCK; LOAD_CONST None
            116, 0, 0, 105, 1, 0, 100, 2, 0, 131, 1, 0, 1,  # 11..24 log.append("fin")
            88, 100, 1, 0, 83,  # 24..29 END_FINALLY; return None
        ]),
        (99, None, "fin"), ("log", "append"), (), (), (), "t", "vm_finally_ret", 1, b"",
    ),
    {"log": _tf_log}, {},
)
assert _tf_ret == 99 and _tf_log == ["fin"]
_tf_brk = []
py24._exec_code(
    py24.Py24Code(
        0, 0, 4, 0,
        bytes([
            120, 30, 0,         # 0..3   SETUP_LOOP -> 33 (past POP_BLOCK)
            122, 5, 0,          # 3..6   SETUP_FINALLY -> 11
            80,                 # 6..7   BREAK_LOOP
            87, 100, 0, 0,      # 7..11  POP_BLOCK; LOAD_CONST None
            116, 0, 0, 105, 1, 0, 100, 1, 0, 131, 1, 0, 1,  # 11..24 log.append("brk")
            88,                 # 24..25 END_FINALLY
            113, 3, 0,          # 25..28 JUMP_ABSOLUTE 3 (never reached)
            100, 0, 0, 83,      # 28..32 return None
            87, 100, 0, 0, 83,  # 32..37 POP_BLOCK; return None
        ]),
        (None, "brk"), ("log", "append"), (), (), (), "t", "vm_finally_brk", 1, b"",
    ),
    {"log": _tf_brk}, {},
)
assert _tf_brk == ["brk"]
_tf_cnt = []
py24._exec_code(
    py24.Py24Code(
        0, 1, 4, 0,
        bytes([
            100, 0, 0, 125, 0, 0,  # 0..6   i = 0
            120, 49, 0,            # 6..9   SETUP_LOOP -> 58 (past POP_TOP; POP_BLOCK)
            124, 0, 0, 100, 1, 0, 106, 0, 0, 111, 35, 0, 1,  # 9..22 while i < 2: (ip=21+35=56)
            124, 0, 0, 100, 2, 0, 23, 125, 0, 0,             # 22..32 i += 1
            122, 4, 0,             # 32..35 SETUP_FINALLY -> 39
            119, 9, 0,             # 35..38 CONTINUE_LOOP -> 9
            9,                     # 38..39 NOP
            116, 0, 0, 105, 1, 0, 124, 0, 0, 131, 1, 0, 1,   # 39..52 log.append(i)
            88,                    # 52..53 END_FINALLY
            113, 9, 0,             # 53..56 JUMP_ABSOLUTE -> 9
            1, 87, 100, 3, 0, 83,  # 56..62 POP_TOP; POP_BLOCK; return None
        ]),
        (0, 2, 1, None), ("log", "append"), ("i",), (), (), "t", "vm_finally_cnt", 1, b"",
    ),
    {"log": _tf_cnt}, {},
)
assert _tf_cnt == [1, 2]

# Navigation: escape from slightly outside walk polygon, 8-way A*, zero-scale guard.
_out_walk = t.PathFindRegion()
_out_walk.extend([t.vec2(0, 0), t.vec2(60, 0), t.vec2(60, 40), t.vec2(0, 40)])
_out_esc = list(_out_walk.find_path(t.vec2(-5, 20), t.vec2(50, 20)))
assert len(_out_esc) >= 2 and _out_esc[0] == t.vec2(-5, 20) and _out_esc[-1] == t.vec2(50, 20) and _out_walk.is_point_inside(_out_esc[1])
assert all(int(q.x - p.x) != 0 or int(q.y - p.y) != 0 for p, q in zip(_out_esc, _out_esc[1:]))
_shallow_out = list(_out_walk.find_path(t.vec2(-0.5, 20), t.vec2(50, 20)))
assert len(_shallow_out) >= 2 and _shallow_out[0] == t.vec2(-0.5, 20) and _shallow_out[-1] == t.vec2(50, 20)
assert all(int(q.x - p.x) != 0 or int(q.y - p.y) != 0 for p, q in zip(_shallow_out, _shallow_out[1:]))
_zero_walk = t.PathFindRegion()
_zero_walk.scale = t.vec2(0, 1)
assert _zero_walk._route_point(t.vec2(10, 20)) == t.vec2(10, 20)
_diag_walk = t.PathFindRegion()
_diag_walk.extend([t.vec2(0, 0), t.vec2(80, 0), t.vec2(80, 80), t.vec2(0, 80)])
_diag_walk.block_regions["mid"] = _rect_rgn(30, 20, 46, 60)
_diag_path = list(_diag_walk.find_path(t.vec2(10, 40), t.vec2(70, 40)))
assert len(_diag_path) >= 3 and not _hits_rect(_diag_path, 30, 46, 20, 60)

# Effects: 2-arg & 4-arg set_effect_sequence with translated .fx file.
with _tf_test.TemporaryDirectory() as _fx_dir:
    _fx_path = _tf_test.os.path.join(_fx_dir, "tint.fx") if hasattr(_tf_test, "os") else f"{_fx_dir}/tint.fx"
    open(_fx_path, "w").write(
        "float amount;\nsampler2D s0;\n"
        "float4 ps_main(float2 tc : TEXCOORD0) : COLOR {\n"
        "  return tex2D(s0, tc) * amount;\n}\n"
        "technique Render { pass P0 { PixelShader = compile ps_2_0 ps_main(); } }\n"
    )
    _fx_obj = t.AnimatedObject()
    _fx_seq = t.Sequence("fx", 1)
    _fx_seq.bounding_box = t.vec2(4, 4)
    _fx_seq._images = ((4, 4, bytes(16), 77, 3),)
    _fx_obj.sequences["s"] = _fx_seq
    _fx_obj.states["s"] = t.State("s")
    _fx_obj.state = "s"
    _fx_obj.load_effect(_fx_path, "Render")
    _fx_obj.set_effect_float("amount", 0.5)
    _fx_obj.set_effect_sequence("s0", _fx_seq)
    _fx_obj.set_effect_sequence("s1", "s1Size", 0, _fx_seq)
    _fx_obj.enable_effect = True
    t.session.begin_frame()
    _fx_obj.update(0.016)
    assert t.session.pending_sprites == 1

# The old state's update runs after link changes state, as in AnimatedObject_.cpp.
_actor = t.AnimatedObject()
_events = []
_actor.states["a"] = t.State(None, on_update=lambda dt: _events.append("a"),
                             on_exit=lambda: _events.append("exit"), link=lambda: "b")
_actor.states["b"] = t.State(None, on_enter=lambda: _events.append("enter"),
                             on_update=lambda dt: _events.append("b"))
_actor.state = "a"
_actor.update(0.05)
_actor.update(0.05)
assert _events == ["exit", "enter", "a", "b"]
_actor._release()
assert not _actor.states and _actor.state is None
eff.set_effect_vector("rgb", [0.2, 0.3, 0.4])
assert eff._effect_params["rgb"] == (0.2, 0.3, 0.4)
assert eff._effect_params["m"] == (1, 0, 0, 1) + (0,) * 12

# T33 regression: native fields live outside __dict__, surviving forceUnload delattr sweeps.
class _NullGetattrAnim(t.AnimatedObject):
    def __getattr__(self, name):
        return None

_fu_objs = [t.GameObject(), _NullGetattrAnim(), t.LayerImage(), t.TextRenderObject()]
for _o in _fu_objs:
    _o.custom_py = 123
    for _k in list(_o.__dict__.copy()):
        delattr(_o, _k)
    assert isinstance(_o.objects, dict) and isinstance(_o.sounds, dict)
    assert "custom_py" not in _o.__dict__
assert isinstance(_fu_objs[1].states, dict) and isinstance(_fu_objs[1].sequences, dict)
try:
    delattr(_fu_objs[1], "states")
    raise AssertionError("expected AttributeError")
except AttributeError:
    pass
assert _fu_objs[2].sequence is None and _fu_objs[3].sequence is None

# Sequence: natural end leaves frame sounds playing, preserves local position, is_over clears on next render(), reversed frame=0 mirrors and stops, stop() rewinds frame sounds.
_seq_anim = t.AnimatedObject()
_seq_anim.position = t.vec2(100, 200)
_seq_anim.add_sound("s", str(root / "switch.wav"))
_fsnd = _seq_anim.sounds["s"]
_fsnd.position = t.vec2(5, 6)
_seq_anim.add_sound_sequence("clip", root / "lens", (0, 1, 2), ((0, "s"),))
_seq = _seq_anim.sequences["clip"]
_seq.fps = 24
_seq.play()
_seq.render(1 / 24.0, _seq_anim)
assert _fsnd.is_playing and _fsnd.position == t.vec2(5, 6)
_seq.render(1.0, _seq_anim)
assert _seq.is_over and not _seq.is_playing and _fsnd.is_playing
_seq.render(0.0, _seq_anim)
assert not _seq.is_over
_seq.reversed = True
_seq.play()
_seq.frame = 0
assert _seq.frame == _seq.frame_count - 1 and not _seq.is_playing
_fsnd.prolonged = False
_fsnd.play()
assert _fsnd.is_playing
_seq.stop()
assert not _fsnd.is_playing

# State: bound methods are held weakly; plain functions/lambdas are preserved.
class _CbTarget:
    def hit(self):
        return "alive"

_cb_obj = _CbTarget()
_st = t.State(None, on_enter=_cb_obj.hit, link=lambda: "ok")
assert _st.on_enter() == "alive" and _st.link() == "ok"
del _cb_obj
_gc_test = __import__("gc")
_gc_test.collect()
assert _st.on_enter() is None and _st.link() == "ok"

# update_sounds computes world position without mutating local sound.position.
_snd_parent = t.GameObject()
_snd_parent.position = t.vec2(100, 200)
_snd_parent.add_sound("loc", str(root / "switch.wav"))
_loc_snd = _snd_parent.sounds["loc"]
_loc_snd.position = t.vec2(10, 20)
_snd_parent.update_sounds(0.016)
assert _loc_snd.position == t.vec2(10, 20)

# Py2 eager builtins (map/filter/zip/range) and dict list methods in interpreter and _compile_hot.
_py2_seen = []
def _py2_mark(x):
    _py2_seen.append(x)
    return x

_py2_bc_fn = py24.Py24Function(
    py24.Py24Code(
        1, 1, 8, 0,
        bytes([
            116, 0, 0, 116, 1, 0, 124, 0, 0, 131, 2, 0, 1,
            116, 0, 0, 100, 0, 0, 100, 1, 0, 100, 2, 0, 103, 2, 0, 100, 3, 0, 103, 1, 0, 131, 3, 0,
            116, 2, 0, 100, 0, 0, 100, 4, 0, 100, 1, 0, 100, 2, 0, 103, 3, 0, 131, 2, 0,
            116, 2, 0, 100, 0, 0, 100, 4, 0, 100, 1, 0, 102, 2, 0, 131, 2, 0,
            116, 2, 0, 116, 3, 0, 100, 5, 0, 131, 2, 0,
            116, 4, 0, 100, 1, 0, 100, 2, 0, 103, 2, 0, 100, 3, 0, 100, 6, 0, 103, 2, 0, 131, 2, 0,
            116, 5, 0, 100, 3, 0, 131, 1, 0,
            116, 6, 0, 105, 7, 0, 131, 0, 0,
            116, 6, 0, 105, 8, 0, 131, 0, 0,
            116, 6, 0, 105, 9, 0, 131, 0, 0,
            116, 10, 0, 105, 7, 0, 131, 0, 0,
            116, 10, 0, 105, 8, 0, 131, 0, 0,
            116, 10, 0, 105, 9, 0, 131, 0, 0,
            102, 12, 0, 83,
        ]),
        (None, 1, 2, 3, 0, "aba", 4),
        ("map", "mark", "filter", "nota", "zip", "range", "d", "keys", "values", "items", "td"),
        ("g",), (), (), "t", "py2_builtins_test", 1, b"",
    ),
    {
        "mark": _py2_mark,
        "nota": lambda c: c != "a",
        "d": {"k": 1},
        "td": t.tanita2_dict({"k": 2}),
    },
    {},
)
for _i in range(10):
    _py2_seen.clear()
    _res = _py2_bc_fn((x for x in (10, 20)))
    assert _py2_seen == [10, 20]
    assert _res == (
        [(1, 3), (2, None)],
        [1, 2],
        (1,),
        "b",
        [(1, 3), (2, 4)],
        [0, 1, 2],
        ["k"],
        [1],
        [("k", 1)],
        ["k"],
        [2],
        [("k", 2)],
    )
    assert all(isinstance(_res[j], list) for j in (4, 5, 6, 7, 8, 9, 10, 11))
assert _py2_bc_fn._compiled is not None

# Transform stack: custom update() skipping begin_update() must not apply wrapper's transform.
_ts_layer = t.GameObject()
_ts_layer.position = t.vec2(10, 20)
_ts_wrapper = t.GameObject()
_ts_wrapper.position = t.vec2(0, -211)
_ts_wrapper.update = lambda dt: [c.update(dt) for c in _ts_wrapper.objects.values()]
_ts_actor = t.GameObject()
_ts_actor.position = t.vec2(5, 6)
_ts_rgn = _rect_rgn(-2, -2, 2, 2)
_ts_actor.objects["r"] = _ts_rgn
_ts_layer.objects["w"] = _ts_wrapper
_ts_wrapper.objects["a"] = _ts_actor
assert _ts_actor.absolute_position == t.vec2(15, -185)
_ts_layer.update(0.016)
assert _ts_actor.parent is _ts_wrapper
assert _ts_actor.absolute_position == t.vec2(15, 26)
assert _ts_rgn.is_point_inside(t.vec2(15, 26))
assert not _ts_rgn.is_point_inside(t.vec2(15, -185))
