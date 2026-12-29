"""Python conveniences built over native Tanita2 types."""
from collections import OrderedDict as _OrderedDict
import gc as _gc
import heapq as _heapq
import math as _math
from pathlib import Path as _Path
import random as _random
import weakref as _weakref
from enum import IntEnum as _IntEnum

session = Session()
_voices = _weakref.WeakSet()
_videos = _weakref.WeakSet()
_UPDATE_STACK = []
_NO_DYN = object()


def mix_audio(frames):
    """Return interleaved stereo PCM for the host, at 48 kHz."""
    return _mix_audio(session, list(_voices), frames)

def _stop_media():
    for video in list(_videos):
        video.stop()
    for sound in list(_voices):
        sound.rewind()


pause = session.pause
resume = session.resume
quit_game = session.quit_game
mount_archive = session.mount_archive


def unmount_archive():
    _ARCHIVE_CACHE.clear()
    session.unmount_archive()
show_cursor = session.show_cursor
setCursorAcceleration = session.set_cursor_acceleration
save_screenshot = session.save_screenshot


def set_sound_volume(value):
    session.volume(0, value / 100)


def set_music_volume(value):
    session.volume(1, value / 100)


def set_video_volume(value):
    session.volume(2, value / 100)


def empty_function(*args, **kwargs):
    return None


class ResourceType(_IntEnum):
    RESOURCE_TYPE_PNG = 1  # Legacy GameObject_.cpp maps PNG to DDS
    RESOURCE_TYPE_WAV = 3
    RESOURCE_TYPE_RGN = 4
    RESOURCE_TYPE_PTH = 5
    RESOURCE_TYPE_OGG = 6


class ResourceId:
    def __init__(self, path, kind):
        if isinstance(path, bool):
            raise TypeError("invalid ResourceId path")
        if isinstance(path, int) and not 0 <= path <= 0xffffffff:
            raise ValueError("ResourceId hash out of range")
        self.path = path
        self.kind = ResourceType(kind)


def _resolve_dir_hash(path):
    if isinstance(path, int) and not isinstance(path, bool):
        if not 0 <= path <= 0xffffffff:
            raise ValueError("ResourceId hash out of range")
        return path
    return _hash(str(path))


def _is_archive_id(rid):
    if not isinstance(rid, ResourceId):
        return False
    if isinstance(rid.path, int) and not isinstance(rid.path, bool):
        return True
    return not _resolve_path(rid.path).exists()


def _resolve_ci(base, rel_parts):
    cur = _Path(base)
    for part in rel_parts:
        if not part or part == ".":
            continue
        if part == "..":
            return None
        cand = cur / part
        if cand.exists():
            cur = cand
            continue
        if not cur.is_dir():
            return None
        lower = part.lower()
        found = next((child for child in cur.iterdir() if child.name.lower() == lower), None)
        if found is None:
            return None
        cur = found
    return cur


def _resolve_path(path):
    raw = str(path).replace("\\", "/")
    p = _Path(raw)
    if p.exists():
        return p
    root = session.game_root
    if root and not p.is_absolute():
        cand = _Path(root) / p
        if cand.exists():
            return cand
        ci = _resolve_ci(root, raw.split("/"))
        if ci is not None:
            return ci
    return p


class _SlotField:
    """Expose a writable native-style attribute backed by a slot outside __dict__."""
    __slots__ = ("slot", "name")

    def __init__(self, slot):
        self.slot = slot

    def __set_name__(self, owner, name):
        self.name = name

    def __get__(self, obj, owner=None):
        if obj is None:
            return self
        try:
            return getattr(obj, self.slot)
        except AttributeError:
            raise AttributeError(self.name) from None

    def __set__(self, obj, value):
        setattr(obj, self.slot, value)

    def __delete__(self, obj):
        raise AttributeError(self.name)


class _WeakCallback:
    __slots__ = ("_obj", "_func")

    def __init__(self, fn):
        self._obj = _weakref.ref(fn.__self__)
        self._func = fn.__func__

    def __call__(self, *args, **kwargs):
        obj = self._obj()
        if obj is None:
            return None
        return self._func(obj, *args, **kwargs)


def _wrap_callback(value):
    if value is None:
        return empty_function
    if getattr(value, "__self__", None) is not None and hasattr(value, "__func__"):
        try:
            return _WeakCallback(value)
        except TypeError:
            return value
    return value


class State:
    __slots__ = ("__dict__", "_c_sequence", "_c_on_enter", "_c_on_update", "_c_on_exit", "_c_link", "_c_parent")
    sequence = _SlotField("_c_sequence")
    parent = _SlotField("_c_parent")

    @property
    def on_enter(self):
        return self._c_on_enter

    @on_enter.setter
    def on_enter(self, value):
        self._c_on_enter = _wrap_callback(value)

    @property
    def on_update(self):
        return self._c_on_update

    @on_update.setter
    def on_update(self, value):
        self._c_on_update = _wrap_callback(value)

    @property
    def on_exit(self):
        return self._c_on_exit

    @on_exit.setter
    def on_exit(self, value):
        self._c_on_exit = _wrap_callback(value)

    @property
    def link(self):
        return self._c_link

    @link.setter
    def link(self, value):
        self._c_link = _wrap_callback(value)

    def __init__(self, sequence, on_enter=None, on_update=None, on_exit=None, link=None):
        self._c_parent = None
        self.sequence = sequence
        self.on_enter = on_enter
        self.on_update = on_update
        self.on_exit = on_exit
        self.link = link


class tanita2_dict(dict):
    def has_key(self, key):
        return key in self

    def iterkeys(self):
        return list(self)

    def iteritems(self):
        return list(self.items())

    def itervalues(self):
        return list(self.values())

    def swap(self, a, b):
        if a == b:
            return
        if a not in self or b not in self:
            raise KeyError("invalid swap keys")
        keys = list(self)
        i, j = keys.index(a), keys.index(b)
        keys[i], keys[j] = keys[j], keys[i]
        self._reorder(keys)

    def _reorder(self, keys):
        items = [(k, self[k]) for k in keys]
        dict.clear(self)
        dict.update(self, items)

    def push_front(self, key, value):
        if self.get(key) is not value or key not in self:
            self[key] = value
        self._reorder([key] + [k for k in self if k != key])


class objects_dict(tanita2_dict):
    def __init__(self, owner):
        super().__init__()
        self.owner = _weakref.ref(owner)

    def __setitem__(self, key, obj):
        ancestor = self.owner()
        while ancestor is not None:
            if ancestor is obj:
                raise ValueError("object hierarchy cycle")
            ancestor = ancestor.parent
        previous = obj.parent
        # Scripts insert into the destination before removing the old key.
        if self.get(key) is obj:
            return
        obj._parent = self.owner
        obj._dyn_parent = _NO_DYN
        obj._c_name = key
        try:
            construct = getattr(obj, "construct", None)
            if previous is None and callable(construct):
                construct()
        except BaseException:
            obj._parent = None
            raise
        if key in self:
            self._detach(key)
        super().__setitem__(key, obj)

    def _detach(self, key):
        obj = self[key]
        if obj.parent is self.owner() and not getattr(obj, "_updating", False):
            if not any(k != key and v is obj for k, v in self.items()):
                obj._parent = None

    def __delitem__(self, key):
        self._detach(key)
        super().__delitem__(key)

    def clear(self):
        for key in list(self):
            del self[key]


class objects_dict_with_nodes(objects_dict):
    def __setitem__(self, key, obj):
        super().__setitem__(key, obj)


class GameObject:
    __slots__ = (
        "__dict__",
        "__weakref__",
        "_c_objects",
        "_c_sounds",
        "_c_position",
        "_c_scale",
        "_c_rotation",
        "_c_name",
        "_parent",
        "_dyn_parent",
        "_updating",
        "_effect",
        "_effect_enabled",
        "_effect_active",
        "_effect_technique",
        "_effect_params",
    )
    objects = _SlotField("_c_objects")
    sounds = _SlotField("_c_sounds")
    position = _SlotField("_c_position")
    scale = _SlotField("_c_scale")
    rotation = _SlotField("_c_rotation")
    name = _SlotField("_c_name")

    def __init__(self):
        self._parent = None
        self._dyn_parent = _NO_DYN
        self._updating = False
        self._c_name = ""
        self._c_objects = objects_dict(self)
        self._c_sounds = tanita2_dict()
        self._c_position = vec2(0, 0)
        self._c_scale = vec2(1, 1)
        self._c_rotation = 0
        self._effect = None
        self._effect_enabled = False
        self._effect_active = False
        self._effect_technique = "Render"
        self._effect_params = {}

    @property
    def enable_effect(self):
        return self._effect_enabled

    @enable_effect.setter
    def enable_effect(self, value):
        self._effect_enabled = bool(value)

    def load_effect(self, path, default_technique="Render"):
        self._effect = str(path.path if isinstance(path, ResourceId) else path)
        self._effect_technique = str(default_technique)
        self._effect_params.clear()

    def set_effect_technique(self, technique):
        self._effect_technique = str(technique)

    def set_effect_float(self, name, value):
        v = float(value)
        if not _math.isfinite(v):
            raise ValueError("effect float must be finite")
        self._effect_params[str(name)] = v

    def set_effect_int(self, name, value):
        if isinstance(value, bool) or not isinstance(value, int):
            raise TypeError("expected int")
        self._effect_params[str(name)] = value

    def set_effect_matrix(self, name, value):
        # D3DX accepts up to sixteen components. Zero unused entries
        # deterministically and preserve the matrix type for short tuples.
        data = tuple(float(x) for x in tuple(value)[:16])
        if not all(map(_math.isfinite, data)):
            raise ValueError("effect matrix must be finite")
        self._effect_params[str(name)] = data + (0.0,) * (16 - len(data))

    def set_effect_vector(self, name, value):
        data = tuple(float(x) for x in tuple(value)[:4])
        if len(data) < 2 or not all(map(_math.isfinite, data)):
            raise ValueError("expected at least two finite vector components")
        self._effect_params[str(name)] = data

    def set_effect_vec2(self, name, value):
        self._effect_params[str(name)] = vec2(value)

    def set_effect_sequence(self, name, seq, index=None, sequence=None):
        if sequence is not None:
            self._effect_params[str(name)] = (str(seq), int(index), sequence)
        elif index is not None:
            raise TypeError("set_effect_sequence expects (name, seq) or (param_name, size_param_name, index, seq)")
        else:
            self._effect_params[str(name)] = seq

    def begin_update(self):
        top = _UPDATE_STACK[-1] if _UPDATE_STACK else None
        if top is not self:
            self._dyn_parent = _weakref.ref(top) if top is not None else None
        _UPDATE_STACK.append(self)
        if self._effect_enabled and self._effect:
            self._effect_active = session._begin_effect(
                self._effect, self._effect_technique, self._effect_params
            )

    def end_update(self):
        if self._effect_active:
            self._effect_active = False
            session._end_effect()
        if _UPDATE_STACK and _UPDATE_STACK[-1] is self:
            _UPDATE_STACK.pop()
        else:
            for i in range(len(_UPDATE_STACK) - 1, -1, -1):
                if _UPDATE_STACK[i] is self:
                    del _UPDATE_STACK[i]
                    break

    @property
    def parent(self):
        parent = getattr(self, "_parent", None)
        return parent() if parent else None

    @property
    def absolute_rotation(self):
        a = self._world(vec2(0, 0))
        b = self._world(vec2(1, 0))
        result = _math.degrees(_math.atan2(b.y - a.y, b.x - a.x))
        return result + 360.0 if result < 0 else result

    def _world(self, p):
        rotation, scale, pos = self._c_rotation, self._c_scale, self._c_position
        if rotation == 0 and scale.x == scale.y == 1:
            q = pos + p
        else:
            rad = _math.radians(rotation)
            c, s = _math.cos(rad), _math.sin(rad)
            x, y = p.x * scale.x, p.y * scale.y
            q = pos + vec2(c*x-s*y, s*x+c*y)
        parent_ref = self._parent if self._dyn_parent is _NO_DYN else self._dyn_parent
        parent = parent_ref() if parent_ref is not None else None
        return parent._world(q) if parent is not None else q

    def _world_points(self, points):
        # Share lookups across vertices, retaining vec2 rounding at every parent.
        # Nothing survives this call, so in-place mutations need no invalidation.
        node = self
        gw = GameObject._world
        while node is not None:
            if type(node)._world is not gw:
                return [node._world(p) for p in points]
            pos, scale, angle = node._c_position, node._c_scale, node._c_rotation
            sx, sy = scale.x, scale.y
            if angle == 0 and sx == sy == 1:
                points = [pos + p for p in points]
            else:
                rad = _math.radians(angle)
                c, s = _math.cos(rad), _math.sin(rad)
                points = [pos + vec2(c*x-s*y, s*x+c*y)
                          for x, y in ((p.x*sx, p.y*sy) for p in points)]
            parent_ref = node._parent if node._dyn_parent is _NO_DYN else node._dyn_parent
            node = parent_ref() if parent_ref is not None else None
        return points

    def _world_points_xy(self, points):
        # Float tuple transform avoiding per-level PyO3 vec2 allocations and merging offsets.
        node = self
        gw = GameObject._world
        rad_fn = _math.radians
        cos_fn = _math.cos
        sin_fn = _math.sin
        ox = oy = 0.0
        while node is not None:
            if type(node)._world is not gw:
                if ox != 0.0 or oy != 0.0:
                    points = [(x + ox, y + oy) for x, y in points]
                return [(q.x, q.y) for q in (node._world(vec2(x, y)) for x, y in points)]
            pos = node._c_position
            px, py = pos.x, pos.y
            scale = node._c_scale
            sx, sy = scale.x, scale.y
            angle = node._c_rotation
            if angle == 0 and sx == 1 and sy == 1:
                ox += px
                oy += py
            else:
                if ox != 0.0 or oy != 0.0:
                    points = [(x + ox, y + oy) for x, y in points]
                    ox = oy = 0.0
                rad = rad_fn(angle)
                c, s = cos_fn(rad), sin_fn(rad)
                points = [(px + c * (x * sx) - s * (y * sy), py + s * (x * sx) + c * (y * sy))
                          for x, y in points]
            parent_ref = node._parent if node._dyn_parent is _NO_DYN else node._dyn_parent
            node = parent_ref() if parent_ref is not None else None
        if ox != 0.0 or oy != 0.0:
            return [(x + ox, y + oy) for x, y in points]
        return points

    @property
    def absolute_position(self):
        return self._world(vec2(0, 0))

    def update_children(self, dt):
        objs = self._c_objects
        n = len(objs)
        if not n:
            return
        if n == 1:
            key, child = next(iter(objs.items()))
            fn = getattr(child, "update", None)
            if callable(fn):
                child._updating = True
                try:
                    fn(dt)
                finally:
                    child._updating = False
                    if (objs.get(key) is not child and child.parent is self
                            and not any(v is child for v in objs.values())):
                        child._parent = None
            return
        objs_get = objs.get
        for key, child in list(objs.items()):
            if objs_get(key) is not child:
                continue
            fn = getattr(child, "update", None)
            if callable(fn):
                child._updating = True
                try:
                    fn(dt)
                finally:
                    child._updating = False
                    if (objs_get(key) is not child and child.parent is self
                            and not any(v is child for v in objs.values())):
                        child._parent = None

    def _add_voice(self, name, path, music, streaming=False):
        if _is_archive_id(path):
            sound = _load_archive_sound(session, _resolve_dir_hash(path.path), None, music)
        else:
            if isinstance(path, ResourceId):
                path = path.path
            if not isinstance(path, (str, bytes)) and not hasattr(path, "__fspath__"):
                raise ValueError("sound requires a direct file path")
            resolved = _resolve_path(path)
            use_stream = streaming or (music and str(resolved).lower().endswith((".ogg", ".ogm")))
            sound = _load_streaming_sound(str(resolved), music) if use_stream else _load_sound(str(resolved), music)
        if name in self.sounds:
            self.sounds[name].rewind()
        self.sounds[name] = sound
        _voices.add(sound)

    def add_sound(self, name, path):
        self._add_voice(name, path, False)

    def add_music(self, name, path):
        self._add_voice(name, path, True)

    def add_streaming_sound(self, name, path):
        self._add_voice(name, path, False, streaming=True)

    def update_sounds(self, dt):
        sounds = self._c_sounds
        if not sounds:
            return
        for sound in sounds.values():
            if not sound.nonpositionable:
                wp = self._world(sound.position)
                sound.render((wp.x, wp.y))
            else:
                sound.render()

    def update(self, dt):
        self.begin_update()
        try:
            self.update_children(dt)
            self.update_sounds(dt)
        finally:
            self.end_update()

    def _release(self):
        for obj in list(self.objects.values()):
            obj._release()
        self.objects.clear()
        for sound in self.sounds.values():
            sound.rewind()
        self.sounds.clear()


class Point(GameObject):
    __slots__ = ()

    @staticmethod
    def distance(a, b):
        return _math.hypot(b.x - a.x, b.y - a.y)

    def bezier(self, points, k):
        a = list(points)
        while len(a) > 1:
            a = [x*(1-k) + y*k for x, y in zip(a, a[1:])]
        return a[0] if a else vec2(0, 0)


class Layer(GameObject):
    __slots__ = ()

    def __init__(self):
        super().__init__()
        self.objects = objects_dict_with_nodes(self)


class PointContainer(GameObject):
    # Engine containers are mutable scene nodes, keyed by identity in scripts.
    __slots__ = ("_pts",)
    __hash__ = object.__hash__

    def __init__(self):
        GameObject.__init__(self)
        self._pts = []

    def __eq__(self, other):
        return self is other

    def __ne__(self, other):
        return self is not other

    def __len__(self):
        return len(self._pts)

    def __getitem__(self, index):
        return self._pts[index]

    def __setitem__(self, index, value):
        self._pts[index] = value

    def __delitem__(self, index):
        del self._pts[index]

    def __iter__(self):
        return iter(self._pts)

    def __bool__(self):
        return bool(self._pts)

    def __nonzero__(self):
        return bool(self._pts)

    def __contains__(self, item):
        return item in self._pts

    def __repr__(self):
        return repr(self._pts)

    def append(self, value):
        self._pts.append(value)

    push = append

    def extend(self, values):
        self._pts.extend(values)

    def clear(self):
        self._pts.clear()

    def insert(self, index, value):
        self._pts.insert(index, value)

    def pop(self, index=-1):
        return self._pts.pop(index)

    def remove(self, value):
        self._pts.remove(value)

    def index(self, value, *args):
        return self._pts.index(value, *args)

    def count(self, value):
        return self._pts.count(value)

    def reverse(self):
        self._pts.reverse()

    def copy(self):
        return self._pts.copy()

    def load(self, path):
        if _is_archive_id(path):
            self.extend(_archive_points(session, _resolve_dir_hash(path.path), None, int(path.kind)))
            return
        if isinstance(path, ResourceId):
            path = path.path
        self.extend(_points(str(_resolve_path(path))))


class Region(PointContainer):
    __slots__ = ()
    def is_point_inside(self, p):
        if not self:
            return False
        pts = self._world_points_xy([(q.x, q.y) for q in self])
        px, py = p.x, p.y
        inside = False
        ax, ay = pts[-1]
        for bx, by in pts:
            if (ay > py) != (by > py) and px < (bx - ax) * (py - ay) / (by - ay) + ax:
                inside = not inside
            ax, ay = bx, by
        return inside

    def is_inside(self, obj):
        return self.is_point_inside(obj.absolute_position)

    def is_box_intersect(self, other):
        if not self or not other:
            return False
        a = self._world_points(self)
        b = other._world_points(other)
        ax0, ax1 = min(p.x for p in a), max(p.x for p in a)
        ay0, ay1 = min(p.y for p in a), max(p.y for p in a)
        bx0, bx1 = min(p.x for p in b), max(p.x for p in b)
        by0, by1 = min(p.y for p in b), max(p.y for p in b)
        return ax0 <= bx1 and bx0 <= ax1 and ay0 <= by1 and by0 <= ay1


class AnimatedObject(GameObject):
    __slots__ = ("_c_states", "_c_sequences", "_state", "_c_is_inside_zregion")
    sequences = _SlotField("_c_sequences")
    states = _SlotField("_c_states")
    is_inside_zregion = _SlotField("_c_is_inside_zregion")

    def __init__(self):
        # The native constructor always initializes GameObject, even when a
        # script inserts a non-cooperative mixin between the two bases.
        GameObject.__init__(self)
        self._c_states = tanita2_dict()
        self._c_sequences = tanita2_dict()
        self._state = None
        self._c_is_inside_zregion = False

    @property
    def state(self):
        return self._state

    @state.setter
    def state(self, name):
        if not name or name == self._state:
            return
        target = self.states[name]
        if self._state is not None:
            self.states[self._state].on_exit()
        self._state = name
        target.parent = _weakref.proxy(self)
        if target.sequence is not None:
            seq = self.sequences[target.sequence]
            seq.frame = 0
            seq._phase = 0
            seq.play()
        target.on_enter()

    def add_sequence(self, name, path, frames, compressed=True):
        seq = Sequence(path, frames)
        if _is_archive_id(path):
            seq.load_archive(path)
        else:
            raw = path.path if isinstance(path, ResourceId) else path
            if isinstance(raw, (str, _Path)) and _Path(raw).is_dir():
                seq.load_frames(_Path(raw))
        self.sequences[name] = seq

    add_large_sequence = add_sequence

    def add_sound_sequence(self, name, path, frames, sounds=None, compressed=True):
        self.add_sequence(name, path, frames, compressed)
        seq = self.sequences[name]
        if sounds:
            if isinstance(sounds, dict):
                pairs = sounds.items()
            else:
                pairs = []
                for i, item in enumerate(sounds):
                    if (
                        isinstance(item, (tuple, list))
                        and len(item) == 2
                        and isinstance(item[0], int)
                        and not isinstance(item[0], bool)
                    ):
                        pairs.append((item[0], item[1]))
                    else:
                        pairs.append((i, item))
            for idx, snd_name in pairs:
                if snd_name is None:
                    continue
                if snd_name in self.sounds:
                    snd = self.sounds[snd_name]
                elif isinstance(snd_name, (ResourceId, str, _Path)):
                    key = f"__seq_{name}_{idx}"
                    self.add_sound(key, snd_name)
                    snd = self.sounds[key]
                else:
                    continue
                seq._frame_sounds.setdefault(int(idx), []).append(snd)

    add_large_sound_sequence = add_sound_sequence

    def add_video_sound_sequence(self, name, path):
        raw = path.path if isinstance(path, ResourceId) else path
        resolved = str(_resolve_path(raw))
        seq = VideoSequence(path, resolved)
        snd = _load_streaming_sound(resolved, False)
        snd.group = 2
        snd.volume = 100
        snd.nonpositionable = True
        self.sounds[f"__video_{name}"] = snd
        _voices.add(snd)
        seq._video_sound = snd
        self.sequences[name] = seq

    def update(self, dt):
        self.begin_update()
        try:
            if self._c_is_inside_zregion:
                self._c_is_inside_zregion = False
                st = self._state
                if st is not None:
                    seq_name = self._c_states[st]._c_sequence
                    if seq_name:
                        self._c_sequences[seq_name]._update_quad(self)
                self.update_children(dt)
                return
            if self._c_sounds:
                self.update_sounds(dt)
            st = self._state
            if st is not None:
                current = self._c_states[st]
                nxt = current._c_link()
                if nxt and nxt != st:
                    self.state = nxt
                # The native update retains the state captured before link().
                current._c_on_update(dt)
                seq_name = current._c_sequence
                if seq_name:
                    self._c_sequences[seq_name].render(dt, self)
            self.update_children(dt)
        finally:
            self.end_update()


    def _release(self):
        self.sequences.clear()
        self.states.clear()
        self._state = None
        super()._release()


_NEXT_TEX_ID = 0


def _alloc_tex_id():
    global _NEXT_TEX_ID
    _NEXT_TEX_ID += 1
    return _NEXT_TEX_ID


_ARCHIVE_IMAGE_LIMIT = 64 << 20
_ARCHIVE_EAGER_LIMIT = 64 << 10
_ARCHIVE_GLOBAL_BUDGET = 32 << 20


class _ArchiveCache:
    """Global bounded LRU cache of decoded archive RGBA frames."""
    def __init__(self):
        self._items = _OrderedDict()
        self.used_bytes = 0

    def get(self, key):
        item = self._items.get(key)
        if item is not None:
            self._items.move_to_end(key)
        return item

    def put(self, key, item, budget):
        size = len(item[2])
        if size > budget:
            return
        old = self._items.pop(key, None)
        if old is not None:
            self.used_bytes -= len(old[2])
        while self._items and self.used_bytes + size > budget:
            _, evicted = self._items.popitem(last=False)
            self.used_bytes -= len(evicted[2])
        self._items[key] = item
        self.used_bytes += size

    def clear(self):
        self._items.clear()
        self.used_bytes = 0


_ARCHIVE_CACHE = _ArchiveCache()


class _ArchiveFrames:
    """Decode archive animations on demand through the global bounded LRU cache."""
    def __init__(self, frames, directory, kind):
        self.frames = frames
        self.directory = directory
        self.kind = kind
        self.index = self.image = None

    def __getitem__(self, frame):
        index = self.frames[frame]
        if index == self.index and self.image is not None:
            return self.image
        key = (self.directory, index, self.kind)
        item = _ARCHIVE_CACHE.get(key)
        if item is None:
            w, h, _, _, fmt, data = _archive_texture_raw(session, self.directory, index, self.kind)
            if len(data) > _ARCHIVE_IMAGE_LIMIT:
                raise ValueError("frame exceeds 64 MiB")
            item = (w, h, data, _alloc_tex_id(), fmt)
            _ARCHIVE_CACHE.put(key, item, min(_ARCHIVE_GLOBAL_BUDGET, _ARCHIVE_IMAGE_LIMIT))
        self.image = item
        self.index = index
        return item


class Sequence:
    __slots__ = (
        "__dict__",
        "__weakref__",
        "_c_path",
        "_c_frames",
        "_images",
        "_frame_sounds",
        "_video_sound",
        "_c_position",
        "_c_bounding_box",
        "_c_visible",
        "_c_opacity",
        "_c_layer",
        "_c_horizontal_flip",
        "_c_vertical_flip",
        "_quad",
        "_c_frame",
        "_c_fps",
        "_c_looped",
        "_c_reversed",
        "_c_is_playing",
        "_c_is_over",
        "_phase",
    )
    path = _SlotField("_c_path")
    frames = _SlotField("_c_frames")
    position = _SlotField("_c_position")
    bounding_box = _SlotField("_c_bounding_box")
    visible = _SlotField("_c_visible")
    opacity = _SlotField("_c_opacity")
    layer = _SlotField("_c_layer")
    fps = _SlotField("_c_fps")
    looped = _SlotField("_c_looped")
    reversed = _SlotField("_c_reversed")
    vertical_flip = _SlotField("_c_vertical_flip")
    horizontal_flip = _SlotField("_c_horizontal_flip")
    is_playing = _SlotField("_c_is_playing")
    is_over = _SlotField("_c_is_over")

    def __init__(self, path, frames):
        self._c_path = path
        self._c_frames = tuple(range(frames)) if isinstance(frames, int) else tuple(frames)
        if not self._c_frames:
            raise ValueError("empty sequence")
        self._images = ()
        self._frame_sounds = {}
        self._video_sound = None
        self._c_position = vec2(0, 0)
        self._c_bounding_box = vec2(0, 0)
        self._c_visible = True
        self._c_opacity = 1.0
        self._c_layer = 0
        self._c_horizontal_flip = self._c_vertical_flip = False
        self._quad = None
        self._c_frame = 0
        self._c_fps = 24
        self._c_looped = self._c_reversed = False
        self._c_is_playing = self._c_is_over = False
        self._phase = 0.0

    @property
    def frame(self):
        return self._c_frame

    @frame.setter
    def frame(self, index):
        fc = len(self._c_frames)
        idx = int(index) % fc
        if self._c_reversed:
            idx = fc - 1 - idx
        self._c_frame = idx
        self._c_is_over = False
        self._c_is_playing = False
        self._phase = 0.0

    @property
    def frame_count(self):
        return len(self._c_frames)

    def play(self):
        self._c_is_playing = True
        self._c_is_over = False
        if self._video_sound is not None:
            self._video_sound.play()

    def stop(self):
        self._c_is_playing = False
        self._phase = 0.0
        if self._video_sound is not None:
            self._video_sound.stop()
        for group in self._frame_sounds.values():
            for snd in group:
                if not snd.prolonged:
                    snd.rewind()

    def load_frames(self, directory):
        images, seen, total = [], {}, 0
        first_bounds = None
        for index in self.frames:
            if not isinstance(index, int) or isinstance(index, bool) or index < 0:
                raise ValueError("expected nonnegative frame indices")
            if index in seen:
                images.append(seen[index])
                continue
            path = directory / f"{index}.dds"
            if not path.is_file():
                path = directory / f"{index}.png"
            w, h, bw, bh, fmt, data = _texture_raw(str(path))
            total += len(data)
            if total > 64 << 20:
                raise ValueError("sequence exceeds 64 MiB")
            item = (w, h, data, _alloc_tex_id(), fmt)
            seen[index] = item
            images.append(item)
            if first_bounds is None:
                first_bounds = (bw, bh)
        self._images = tuple(images)
        if first_bounds is not None:
            self.bounding_box = vec2(*first_bounds)

    def load_archive(self, rid):
        dir_hash = _resolve_dir_hash(rid.path)
        kind = int(rid.kind)
        for index in self.frames:
            if not isinstance(index, int) or isinstance(index, bool) or index < 0:
                raise ValueError("expected nonnegative frame indices")
        if _ARCHIVE_IMAGE_LIMIT >= _ARCHIVE_EAGER_LIMIT and len(self.frames) > 1:
            _, _, bw, bh = _archive_texture_bounds(session, dir_hash, self.frames[0], kind)
            self._images = _ArchiveFrames(self.frames, dir_hash, kind)
            self.bounding_box = vec2(bw, bh)
            return
        images, seen, total = [], {}, 0
        first_bounds = None
        eager_limit = min(_ARCHIVE_IMAGE_LIMIT, _ARCHIVE_EAGER_LIMIT)
        for index in self.frames:
            if index in seen:
                images.append(seen[index])
                continue
            w, h, bw, bh, fmt, data = _archive_texture_raw(session, dir_hash, index, kind)
            if first_bounds is None:
                first_bounds = (bw, bh)
            total += len(data)
            if total > eager_limit:
                if len(data) > _ARCHIVE_IMAGE_LIMIT:
                    raise ValueError("frame exceeds 64 MiB")
                if _ARCHIVE_IMAGE_LIMIT >= _ARCHIVE_EAGER_LIMIT:
                    budget = min(_ARCHIVE_GLOBAL_BUDGET, _ARCHIVE_IMAGE_LIMIT)
                    for idx, cached in seen.items():
                        _ARCHIVE_CACHE.put((dir_hash, idx, kind), cached, budget)
                    _ARCHIVE_CACHE.put((dir_hash, index, kind), (w, h, data, _alloc_tex_id(), fmt), budget)
                self._images = _ArchiveFrames(self.frames, dir_hash, kind)
                self.bounding_box = vec2(*first_bounds)
                return
            item = (w, h, data, _alloc_tex_id(), fmt)
            seen[index] = item
            images.append(item)
        self._images = tuple(images)
        if first_bounds is not None:
            self.bounding_box = vec2(*first_bounds)

    def _corners(self, width, height, owner, position=None):
        base = self._c_position if position is None else position
        bx, by = base.x, base.y
        left, right = (bx + width, bx) if self._c_horizontal_flip else (bx, bx + width)
        top, bottom = (by + height, by) if self._c_vertical_flip else (by, by + height)
        pts = ((left, top), (right, top), (right, bottom), (left, bottom))
        return owner._world_points_xy(pts) if owner is not None else list(pts)

    def _update_quad(self, owner, position=None):
        bb = self._c_bounding_box
        self._quad = self._corners(bb.x, bb.y, owner, position)

    def _current_image(self, index=None):
        imgs = self._images
        if not imgs:
            return None
        f = self._c_frame if index is None else int(index)
        if not 0 <= f < len(imgs):
            return None
        img = imgs[f]
        if len(img) == 5:
            return img
        if len(img) == 4:
            return (*img, 0)
        return (*img, 0, 0)

    def _submit(self, image, owner, position=None, yuv=False):
        n = len(image)
        if n == 5:
            w, h, rgba, tex_id, fmt = image
        elif n == 4:
            w, h, rgba, tex_id = image
            fmt = 1 if yuv else 0
        else:
            w, h, rgba = image
            tex_id = 0
            fmt = 1 if yuv else 0
        bb = self._c_bounding_box
        # DDS padding belongs to the texture quad, not to the hit box.
        quad = self._corners(bb.x, bb.y, owner, position)
        self._quad = quad
        opacity = self._c_opacity
        if self._c_visible and opacity > 0:
            if (w, h) != (bb.x, bb.y):
                quad = self._corners(w, h, owner, position)
            session._draw(rgba, (w, h), quad, opacity, self._c_layer, yuv, tex_id, None, fmt)

    def is_inside(self, point):
        if not self.visible or not self._quad:
            return False
        (x, y), (a, b), _, (c, d) = self._quad
        a, b, c, d = a-x, b-y, c-x, d-y
        det = a*d-b*c
        if abs(det) < 1e-10:
            return False
        u = ((point.x-x)*d - (point.y-y)*c) / det
        v = (a*(point.y-y) - b*(point.x-x)) / det
        return 0 <= u < 1 and 0 <= v < 1

    def render(self, dt, owner=None):
        self._c_is_over = False
        if self._c_is_playing and self._c_fps > 0:
            prev = self._c_frame
            phase = self._phase + dt * self._c_fps
            steps = int(phase)
            self._phase = phase - steps
            rev = self._c_reversed
            fc = len(self._c_frames)
            frame = prev + (-steps if rev else steps)
            is_over = not 0 <= frame < fc
            self._c_is_over = is_over
            if self._c_looped:
                self._c_frame = frame % fc
            elif is_over:
                self._c_frame = 0 if rev else fc - 1
                self._c_is_playing = False
                self._phase = 0.0
            else:
                self._c_frame = frame
            if self._video_sound is not None and self._c_is_playing:
                self._video_sound.render()
            if steps > 0 and self._frame_sounds:
                if self._c_looped:
                    played = (
                        (prev - k if rev else prev + k) % fc
                        for k in range(min(steps, fc))
                    )
                elif rev:
                    played = range(prev, max(prev - steps, -1), -1)
                else:
                    played = range(prev, min(prev + steps, fc))
                for idx in played:
                    if idx in self._frame_sounds:
                        snd = _random.choice(self._frame_sounds[idx])
                        snd.rewind()
                        snd.play()
        imgs = self._images
        f = self._c_frame
        if imgs:
            self._submit(imgs[f], owner)
        return self._c_frames[f]


class VideoSequence(Sequence):
    __slots__ = ("_stream", "_image")

    def __init__(self, path, resolved):
        super().__init__(path, 1)
        self._stream = VideoStream(resolved, yuv=True)
        self.bounding_box = vec2(*self._stream.size)
        self.fps = self._stream.fps
        _videos.add(self)
        self._image = None

    def stop(self):
        super().stop()
        self._stream.rewind()
        if self._video_sound is not None:
            self._video_sound.rewind()
        self._image = None
        self._c_frame = 0

    def render(self, dt, owner=None):
        self._c_is_over = False
        if self._c_is_playing:
            if self._c_fps > 0:
                self._phase += dt * self._c_fps
                steps = int(self._phase)
                self._phase -= steps
            else:
                steps = 0
            for _ in range(steps + int(self._image is None)):
                pixels = self._stream.next_frame()
                if pixels is None:
                    self.stop()
                    self._c_is_over = True
                    if self._c_looped:
                        self.play()
                    return
                if self._image is not None:
                    self._c_frame += 1
                self._image = (*self._stream.size, pixels, _alloc_tex_id())
            if self._video_sound is not None:
                self._video_sound.render()
        if self._image is not None:
            self._submit(self._image, owner, yuv=self._stream.yuv)
        return self._c_frame


class Location(GameObject):
    __slots__ = ("_c_width", "_c_height")
    width = _SlotField("_c_width")
    height = _SlotField("_c_height")

    def __init__(self):
        super().__init__()
        self._c_name = ""
        self._c_width = 960
        self._c_height = 540

    def on_update(self, dt):
        self.update(dt)

    def _release(self):
        super()._release()
        _gc.collect()


class KeyPoint:
    __slots__ = ("__dict__", "_c_index", "_c_speed", "_reached")
    index = _SlotField("_c_index")
    speed = _SlotField("_c_speed")

    def __init__(self, index=0, speed=0.0):
        self._c_index = index
        self._c_speed = speed
        self._reached = False

    @property
    def reached(self):
        return self._reached


class KeyPointList(tanita2_dict):
    def __setitem__(self, name, key):
        if not isinstance(key, KeyPoint):
            raise TypeError("expected KeyPoint")
        super().__setitem__(name, key)


class _PathIterator:
    """Legacy movement scripts slice path.__iter__() before enumerating."""
    def __init__(self, path):
        self._path = path
        self._points = iter(path._pts)

    def __iter__(self):
        return self

    def __next__(self):
        return next(self._points)

    def __getitem__(self, index):
        return self._path[index]


class Path(PointContainer):
    __slots__ = (
        "_c_enable_hack",
        "_c_affect_position",
        "_c_affect_rotation",
        "_c_relative_movement",
        "_c_relative_rotation",
        "_keys",
        "_reversed",
        "_route",
        "_seg_len",
        "_speeds",
        "_passed_index",
        "_passed_dist",
        "_angle",
        "_playing",
        "_target",
    )
    enable_hack = _SlotField("_c_enable_hack")
    affect_position = _SlotField("_c_affect_position")
    affect_rotation = _SlotField("_c_affect_rotation")
    relative_movement = _SlotField("_c_relative_movement")
    relative_rotation = _SlotField("_c_relative_rotation")

    def __iter__(self):
        return _PathIterator(self)

    def __init__(self):
        super().__init__()
        self._keys = KeyPointList()
        self._c_affect_position = self._c_affect_rotation = True
        self._c_relative_movement = self._c_relative_rotation = True
        self._c_enable_hack = False
        self._reversed = False
        self._route = []
        self._seg_len = []
        self._speeds = []
        self._passed_index = 0
        self._passed_dist = 0.0
        self._angle = None
        self._playing = False
        self._target = None
        self.detach()

    @property
    def reversed(self):
        return self._reversed

    @reversed.setter
    def reversed(self, value):
        value = bool(value)
        if value == self._reversed:
            return
        self._reversed = value
        if self._target is not None and len(self._route) > 1:
            if value:
                if self._passed_dist == 0.0:
                    if self._passed_index > 0:
                        self._passed_dist = self._seg_len[self._passed_index]
                    elif self._passed_index + 1 < len(self._route):
                        self._passed_index += 1
            else:
                if self._passed_index > 0 and self._passed_dist >= self._seg_len[self._passed_index]:
                    self._passed_dist = 0.0
                elif self._passed_index > 0:
                    self._passed_index -= 1

    @property
    def key_points(self):
        return self._keys

    @property
    def is_playing(self):
        return self._playing

    def stop(self):
        self._playing = False

    def play(self):
        if self._target and self._target() is not None:
            self._playing = True

    def detach(self):
        self.stop()
        self._target = None

    def _current_point(self):
        if not self._route:
            return vec2(0, 0)
        if not self._reversed:
            if self._passed_index >= len(self._route) - 1:
                return self._route[-1]
            length = self._seg_len[self._passed_index + 1]
            if length == 0.0:
                return self._route[self._passed_index]
            t = self._passed_dist / length
            a, b = self._route[self._passed_index], self._route[self._passed_index + 1]
            return a + (b - a) * t
        if self._passed_index <= 0:
            return self._route[0]
        length = self._seg_len[self._passed_index]
        if length == 0.0:
            return self._route[self._passed_index - 1]
        t = self._passed_dist / length
        a, b = self._route[self._passed_index - 1], self._route[self._passed_index]
        return a + (b - a) * t

    def _place_abs(self, obj, pt):
        world = self._world(pt)
        obj.position = world if obj.parent is None else obj.position + (world - obj.absolute_position)

    def attach(self, obj):
        self.detach()
        if obj is None or not self:
            return
        route = list(self)
        n = len(route)
        for key in self._keys.values():
            if (
                not isinstance(key.index, int)
                or isinstance(key.index, bool)
                or not 0 <= key.index < n
                or not _math.isfinite(key.speed)
                or key.speed < 0
            ):
                raise ValueError("invalid path key point")
        seg_len = [0.0] + [
            _math.hypot(route[i].x - route[i - 1].x, route[i].y - route[i - 1].y)
            for i in range(1, n)
        ]
        speeds = [0.0] * n
        start_index = 0
        prev_speed = 0.0
        for key in sorted(self._keys.values(), key=lambda k: k.index):
            key._reached = key.index == (n - 1 if self._reversed else 0)
            dist = sum(seg_len[start_index + 1 : key.index + 1])
            if dist > 1e-6:
                passed = 0.0
                for i in range(start_index, key.index):
                    if i > start_index:
                        passed += seg_len[i]
                    t = passed / dist
                    speeds[i] = prev_speed * (1.0 - t) + key.speed * t
            else:
                for i in range(start_index, key.index):
                    speeds[i] = prev_speed
            prev_speed = key.speed
            start_index = key.index
        for i in range(start_index, n):
            speeds[i] = prev_speed
        self._route = route
        self._seg_len = seg_len
        self._speeds = speeds
        self._target = _weakref.ref(obj)
        self._angle = None
        self._passed_index = n - 1 if self._reversed else 0
        self._passed_dist = seg_len[n - 1] if self._reversed else 0.0
        if self.affect_position:
            if self.relative_movement:
                if self._reversed:
                    obj.position = obj.position + (route[-1] - route[0])
            else:
                self._place_abs(obj, route[-1 if self._reversed else 0])
        self.play()

    def update(self, dt):
        obj = self._target() if self._target else None
        if obj is None:
            if self._playing:
                for key in self._keys.values():
                    key._reached = False
            self.detach()
            return
        if not self._playing:
            return
        if not _math.isfinite(dt) or dt < 0:
            raise ValueError("invalid path step")
        if (not self.affect_position and not self.affect_rotation) or dt == 0:
            return
        for key in self._keys.values():
            key._reached = False
        old_pos = self._current_point()
        last_delta = None
        n = len(self._route)
        while True:
            if not self._reversed:
                if self._passed_index >= n - 1:
                    break
                a_idx = self._passed_index
                b_idx = a_idx + 1
                length = self._seg_len[b_idx]
                v0 = self._speeds[a_idx]
                v1 = self._speeds[b_idx]
                s = self._passed_dist
                delta = self._route[b_idx] - self._route[a_idx]
                if length > 0.0:
                    last_delta = delta
                    frac = min(1.0, max(0.0, s / length))
                    v = _math.sqrt(max(0.0, v0 * v0 * (1.0 - frac) + v1 * v1 * frac))
                    if v + v1 <= 0.0:
                        break
                    t_rem = 2.0 * max(0.0, length - s) / (v + v1)
                    if dt < t_rem:
                        accel = (v1 * v1 - v0 * v0) / (2.0 * length)
                        self._passed_dist = max(0.0, min(length, s + v * dt + 0.5 * accel * dt * dt))
                        break
                else:
                    t_rem = 0.0
                dt -= t_rem
                self._passed_index = b_idx
                self._passed_dist = 0.0
                for key in self._keys.values():
                    if key.index == b_idx:
                        key._reached = True
                if b_idx >= n - 1 or self.enable_hack or dt <= 0.0:
                    break
            else:
                if self._passed_index <= 0:
                    break
                a_idx = self._passed_index
                b_idx = a_idx - 1
                length = self._seg_len[a_idx]
                v0 = self._speeds[a_idx]
                v1 = self._speeds[b_idx]
                s = length - self._passed_dist
                delta = self._route[b_idx] - self._route[a_idx]
                if length > 0.0:
                    last_delta = delta
                    frac = min(1.0, max(0.0, s / length))
                    v = _math.sqrt(max(0.0, v0 * v0 * (1.0 - frac) + v1 * v1 * frac))
                    if v + v1 <= 0.0:
                        break
                    t_rem = 2.0 * max(0.0, self._passed_dist) / (v + v1)
                    if dt < t_rem:
                        accel = (v1 * v1 - v0 * v0) / (2.0 * length)
                        self._passed_dist = max(0.0, min(length, self._passed_dist - (v * dt + 0.5 * accel * dt * dt)))
                        break
                else:
                    t_rem = 0.0
                dt -= t_rem
                self._passed_index = b_idx
                for key in self._keys.values():
                    if key.index == b_idx:
                        key._reached = True
                if b_idx <= 0:
                    self._passed_dist = 0.0
                    break
                self._passed_dist = self._seg_len[b_idx]
                if self.enable_hack or dt <= 0.0:
                    break
        new_pos = self._current_point()
        if self.affect_position:
            if self.relative_movement:
                obj.position = obj.position + (new_pos - old_pos)
            else:
                self._place_abs(obj, new_pos)
        if self.affect_rotation and last_delta is not None:
            angle = _math.degrees(_math.atan2(last_delta.y, last_delta.x))
            if self._angle is None:
                self._angle = obj.rotation - angle
            obj.rotation = angle + (self._angle if self.relative_rotation else 0)
        if (not self._reversed and self._passed_index >= n - 1) or (self._reversed and self._passed_index <= 0):
            self.detach()


def _iter_regions(regions):
    return regions.values() if isinstance(regions, dict) else regions


def _poly_data(region):
    pts = region._world_points(region)
    if len(pts) < 3:
        return None
    xs = [p.x for p in pts]
    ys = [p.y for p in pts]
    edges = []
    n = len(pts)
    for i in range(n):
        a, b = pts[i], pts[(i + 1) % n]
        edges.append((
            a.x, a.y, b.x, b.y,
            min(a.x, b.x), max(a.x, b.x),
            min(a.y, b.y), max(a.y, b.y),
        ))
    return edges, (min(xs), max(xs), min(ys), max(ys))


def _point_in_poly(px, py, poly):
    edges, (minx, maxx, miny, maxy) = poly
    if px < minx or px > maxx or py < miny or py > maxy:
        return False
    inside = False
    for ax, ay, bx, by, _, _, _, _ in edges:
        if (ay > py) != (by > py) and px < (bx - ax) * (py - ay) / (by - ay) + ax:
            inside = not inside
    return inside


def _segment_clear(ax, ay, bx, by, outer, blocks, trapped=()):
    def point_ok(px, py):
        return _point_in_poly(px, py, outer) and not any(_point_in_poly(px, py, blk) for blk in blocks)

    if ax == bx and ay == by:
        return point_ok(ax, ay)
    sminx, smaxx = min(ax, bx), max(ax, bx)
    sminy, smaxy = min(ay, by), max(ay, by)
    dx, dy = bx - ax, by - ay
    ts = [0.0, 1.0]
    for edges, (bminx, bmaxx, bminy, bmaxy) in (outer, *blocks):
        if smaxx < bminx - 1e-9 or sminx > bmaxx + 1e-9 or smaxy < bminy - 1e-9 or sminy > bmaxy + 1e-9:
            continue
        for x1, y1, x2, y2, exmin, exmax, eymin, eymax in edges:
            if smaxx < exmin - 1e-9 or sminx > exmax + 1e-9 or smaxy < eymin - 1e-9 or sminy > eymax + 1e-9:
                continue
            ex, ey = x2 - x1, y2 - y1
            denom = dx * ey - dy * ex
            qx, qy = x1 - ax, y1 - ay
            if abs(denom) > 1e-12:
                t = (qx * ey - qy * ex) / denom
                u = (qx * dy - qy * dx) / denom
                if not trapped and 1e-9 < t < 1.0 - 1e-9 and 1e-9 < u < 1.0 - 1e-9:
                    return False
                if -1e-9 <= t <= 1.0 + 1e-9 and -1e-9 <= u <= 1.0 + 1e-9:
                    ts.append(min(1.0, max(0.0, t)))
            elif abs(qx * dy - qy * dx) <= 1e-9 * max(1.0, abs(dx) + abs(dy)):
                if abs(dx) >= abs(dy):
                    t1, t2 = (x1 - ax) / dx, (x2 - ax) / dx
                else:
                    t1, t2 = (y1 - ay) / dy, (y2 - ay) / dy
                for tv in (t1, t2):
                    if 0.0 < tv < 1.0:
                        ts.append(tv)
    ts.sort()
    allowed = {id(poly) for poly in trapped}
    for t0, t1 in zip(ts, ts[1:]):
        if t1 - t0 > 1e-9:
            tm = 0.5 * (t0 + t1)
            x, y = ax + dx * tm, ay + dy * tm
            if trapped:
                inside = {id(poly) for poly in blocks if _point_in_poly(x, y, poly)}
                if not inside <= allowed or not _point_in_poly(x, y, outer):
                    return False
                allowed = inside
            elif not point_ok(x, y):
                return False
    return True


def _straighten(pts, clear):
    if len(pts) <= 2:
        return pts
    out = [pts[0]]
    cur = 0
    while cur < len(pts) - 1:
        nxt = len(pts) - 1
        while nxt > cur + 1 and not clear(pts[cur], pts[nxt]):
            nxt -= 1
        out.append(pts[nxt])
        cur = nxt
    return out


def _project_goal(a, b, outer, blocks):
    # Match PathFindRegion_.cpp: vertical at b.x, horizontal at b.y, then horizontal at a.y.
    # Test edge intersections instead of walking unbounded distances off screen.
    for vertical, fixed, origin, target in (
        (True, b.x, b.y, a.y),
        (False, b.y, b.x, a.x),
        (False, a.y, b.x, a.x),
    ):
        direction = 1 if target > origin else -1
        distances = []
        for edges, _ in (outer, *blocks):
            for x1, y1, x2, y2, *_ in edges:
                if not vertical:
                    x1, y1, x2, y2 = y1, x1, y2, x2
                if x1 != x2 and min(x1, x2) <= fixed <= max(x1, x2):
                    crossing = y1 + (fixed-x1) * (y2-y1) / (x2-x1)
                    distance = direction * (crossing-origin)
                    if distance >= 0:
                        distances.append(distance)
        for distance in sorted(distances):
            value = origin + direction * (distance + 0.25)
            x, y = (fixed, value) if vertical else (value, fixed)
            if _point_in_poly(x, y, outer) and not any(_point_in_poly(x, y, blk) for blk in blocks):
                return vec2(x, y)
    return None


def _escape_block(a, b, outer, blocks, trapped):
    # Only the initial stretch may lie inside the starting obstacles. Return
    # a short recovery path, so a new search cannot cut through a wall.
    candidates = []
    for edges, _ in trapped:
        for x, y, x2, y2, *_ in edges:
            dx, dy = x2 - x, y2 - y
            length = _math.hypot(dx, dy)
            if not length:
                continue
            t = max(0, min(1, ((a.x-x)*dx + (a.y-y)*dy) / length**2))
            for u in (t, 0):
                px, py = x+u*dx, y+u*dy
                for sign in (-1, 1):
                    p = vec2(px - sign*dy/length*0.01, py + sign*dx/length*0.01)
                    candidates.append((_math.hypot(p.x-a.x, p.y-a.y),
                                       _math.hypot(p.x-b.x, p.y-b.y), p))
    for _, _, p in sorted(candidates, key=lambda item: item[:2]):
        if not _point_in_poly(p.x, p.y, outer) or any(
                _point_in_poly(p.x, p.y, poly) for poly in blocks):
            continue
        if _segment_clear(a.x, a.y, p.x, p.y, outer, blocks, trapped):
            return p


def _escape_outside(a, outer, blocks):
    # Match PathFindRegion_.cpp recovery when the actor starts outside the walk polygon.
    candidates = []
    edges, _ = outer
    for x, y, x2, y2, *_ in edges:
        dx, dy = x2 - x, y2 - y
        length = _math.hypot(dx, dy)
        if not length:
            continue
        t = max(0.0, min(1.0, ((a.x - x) * dx + (a.y - y) * dy) / (length * length)))
        for u in (t, 0.0, 1.0):
            px, py = x + u * dx, y + u * dy
            for sign in (-1.0, 1.0):
                cx = px - sign * dy / length * 0.25
                cy = py + sign * dx / length * 0.25
                candidates.append((_math.hypot(cx - a.x, cy - a.y), cx, cy))
    for _, cx, cy in sorted(candidates, key=lambda item: item[0]):
        if _point_in_poly(cx, cy, outer) and not any(_point_in_poly(cx, cy, poly) for poly in blocks):
            return vec2(cx, cy)
    return None


def _corner_route(a, b, outer, blocks, clear):
    # A thin corridor can fall between every grid row. Try a bounded
    # visibility graph around polygon corners, checking each full segment.
    from collections import deque
    nodes = [a]
    seen = set()
    for edges, _ in (outer, *blocks):
        for x, y, *_ in edges:
            for dx, dy in ((-1,-1), (-1,1), (1,-1), (1,1)):
                p = vec2(x + dx*0.01, y + dy*0.01)
                key = (p.x, p.y)
                if key in seen or not _point_in_poly(*key, outer):
                    continue
                if any(_point_in_poly(*key, block) for block in blocks):
                    continue
                seen.add(key)
                nodes.append(p)
                if len(nodes) > 512:
                    return []
    todo = deque([0])
    prev = {0: None}
    remaining = set(range(1, len(nodes)))
    while todo:
        i = todo.popleft()
        if clear(nodes[i], b):
            chain = [b]
            while i is not None:
                chain.append(nodes[i])
                i = prev[i]
            return chain[::-1]
        for j in sorted(remaining):
            if clear(nodes[i], nodes[j]):
                prev[j] = i
                todo.append(j)
                remaining.remove(j)
    return []


class PathFindRegion(Region):
    __slots__ = ("_c_block_regions",)
    block_regions = _SlotField("_c_block_regions")

    def __init__(self):
        super().__init__()
        self._c_block_regions = tanita2_dict()

    def is_point_inside(self, p):
        return super().is_point_inside(p) and not any(
            region.is_point_inside(p) for region in _iter_regions(self.block_regions))

    def _route_point(self, p):
        # T2 tests collisions in screen space but returns local points plus
        # the walk region's position (PathFindRegion_.cpp, find_path).
        chain = []
        node = self
        while node is not None:
            chain.append(node)
            parent_ref = node._parent if node._dyn_parent is _NO_DYN else node._dyn_parent
            node = parent_ref() if parent_ref is not None else None
        for node in reversed(chain):
            q = p - node.position
            rad = _math.radians(node.rotation)
            c, s = _math.cos(rad), _math.sin(rad)
            sx = node.scale.x if node.scale.x != 0 else 1.0
            sy = node.scale.y if node.scale.y != 0 else 1.0
            p = vec2((c*q.x + s*q.y) / sx, (c*q.y - s*q.x) / sy)
        return p + self.position

    def find_path(self, a, b):
        result = Path()
        if not (_math.isfinite(a.x) and _math.isfinite(a.y) and _math.isfinite(b.x) and _math.isfinite(b.y)):
            return result
        outer = _poly_data(self)
        if outer is None:
            return result
        blocks = []
        trapped = []
        for region in _iter_regions(self.block_regions):
            block = _poly_data(region)
            if block is None:
                continue
            if _point_in_poly(a.x, a.y, block):
                # A character's own footprint moves with it. Do not ignore a
                # stationary obstacle just because it covers the starting point.
                owner = region.parent
                if owner is not None and owner.absolute_position == a:
                    continue
                trapped.append(block)
            blocks.append(block)
        start_a = a
        if not _point_in_poly(a.x, a.y, outer):
            exit_point = _escape_outside(a, outer, blocks)
            if exit_point is None:
                return result
            start_a = exit_point
        elif trapped:
            exit_point = _escape_block(a, b, outer, blocks, trapped)
            if exit_point is None:
                return result
            start_a = exit_point
        if not _point_in_poly(b.x, b.y, outer) or any(_point_in_poly(b.x, b.y, blk) for blk in blocks):
            b = _project_goal(start_a, b, outer, blocks)
            if b is None:
                if start_a != a:
                    result.push(self._route_point(a))
                    result.push(self._route_point(start_a))
                return result

        def clear(p, q):
            return _segment_clear(p.x, p.y, q.x, q.y, outer, blocks)

        def emit(points):
            if start_a != a:
                points = [a, *points]
            filtered = [points[0]]
            for p in points[1:-1]:
                prev_p = filtered[-1]
                if int(p.x - prev_p.x) != 0 or int(p.y - prev_p.y) != 0:
                    filtered.append(p)
            if len(points) >= 2:
                end_p = points[-1]
                if len(filtered) >= 2 and int(end_p.x - filtered[-1].x) == 0 and int(end_p.y - filtered[-1].y) == 0:
                    filtered[-1] = end_p
                else:
                    filtered.append(end_p)
            for p in filtered:
                result.push(self._route_point(p))

        if clear(start_a, b):
            emit([start_a, b])
            return result
        step = 4
        gx, gy = round((b.x - start_a.x) / step), round((b.y - start_a.y) / step)
        # 8-directional A* matching PathFindRegion_.cpp (MicroPather costs).
        moves = (
            (1, 0, 1.0), (-1, 0, 1.0),
            (0, 1, 2.0), (0, -1, 2.0),
            (1, 1, 1.4), (-1, 1, 1.4), (1, -1, 1.4), (-1, -1, 1.4),
        )
        start = (0, 0)
        g_cost = {start: 0.0}
        prev = {start: None}
        pts = {start: start_a}
        closed = set()
        open_heap = [(max(abs(gx), abs(gy)), 0.0, start)]
        while open_heap and len(prev) <= 65536:
            _, cg, cell = _heapq.heappop(open_heap)
            if cell in closed:
                continue
            closed.add(cell)
            cp = pts[cell]
            cx, cy = cell
            if abs(cx - gx) <= 1 and abs(cy - gy) <= 1 and clear(cp, b):
                chain = []
                cur = cell
                while cur is not None:
                    chain.append(pts[cur])
                    cur = prev[cur]
                chain.reverse()
                if chain[-1] != b:
                    chain.append(b)
                emit(_straighten(chain, clear))
                break
            for dx, dy, move_cost in moves:
                nxt = (cx + dx, cy + dy)
                if nxt in closed:
                    continue
                ng = cg + move_cost
                old_g = g_cost.get(nxt)
                if old_g is not None and ng >= old_g:
                    continue
                np = pts.get(nxt)
                if np is None:
                    np = start_a + vec2(nxt[0] * step, nxt[1] * step)
                    if not _point_in_poly(np.x, np.y, outer) or any(_point_in_poly(np.x, np.y, blk) for blk in blocks):
                        continue
                    pts[nxt] = np
                if not clear(cp, np):
                    continue
                g_cost[nxt] = ng
                prev[nxt] = cell
                h = max(abs(nxt[0] - gx), abs(nxt[1] - gy))
                _heapq.heappush(open_heap, (ng + h, ng, nxt))
        if not result:
            corner = _corner_route(start_a, b, outer, blocks, clear)
            if corner:
                emit(corner)
            elif start_a != a:
                result.push(self._route_point(a))
                result.push(self._route_point(start_a))
        return result


class _PythonLogger:
    def __init__(self):
        import logging
        self._log = logging.getLogger("Tanita2")
        self._trace = []

    def write(self, data):
        self._log.info("%s", data)

    def write_warning(self, data):
        self._log.warning("%s", data)

    def write_debug(self, data):
        self._log.debug("%s", data)

    def write_error(self, data):
        self._log.error("%s", data)

    def separator(self):
        self.write("-" * 60)

    def traceback(self, data):
        self._trace.append(str(data))
        self._log.debug("%s", data)

    def engine_traceback(self):
        value = "".join(self._trace)
        self._trace.clear()
        return value + "\n" if value else ""


class LayerImage(GameObject):
    __slots__ = ("_c_sequence",)
    sequence = _SlotField("_c_sequence")

    def __init__(self):
        super().__init__()
        self._c_sequence = None

    def load_image(self, path, compressed=True):
        if _is_archive_id(path):
            w, h, bw, bh, fmt, data = _archive_texture_raw(
                session, _resolve_dir_hash(path.path), None, int(path.kind)
            )
            self.sequence = Sequence(path, (data,))
            self.sequence.bounding_box = vec2(bw, bh)
            self.sequence._images = ((w, h, data, _alloc_tex_id(), fmt),)
            return
        if isinstance(path, ResourceId):
            path = path.path
        self.direct_load_image(_resolve_path(path), compressed)

    def direct_load_image(self, path, compressed=True):
        w, h, bw, bh, fmt, data = _texture_raw(str(_resolve_path(path)))
        self.sequence = Sequence(path, (data,))
        self.sequence.bounding_box = vec2(bw, bh)
        self.sequence._images = ((w, h, data, _alloc_tex_id(), fmt),)

    def update(self, dt):
        self.begin_update()
        try:
            res = self.sequence.render(dt, self) if self.sequence is not None else None
            self.update_children(dt)
            self.update_sounds(dt)
            return res
        finally:
            self.end_update()

    def _release(self):
        self.sequence = None
        super()._release()


_text_viewport = None


class TextRenderObject(GameObject):
    __slots__ = ("_sequence", "_atlas", "_glyphs", "_widths", "_codes", "_width", "_center_align")

    def __init__(self):
        super().__init__()
        self._sequence = None
        self._atlas = None
        self._glyphs = {}
        self._widths = [0] * 256
        self._codes = b""
        self._width = 0.0
        self._center_align = False

    @property
    def sequence(self):
        return self._sequence

    def loadFont(self, directory_path, letter_metrics):
        widths = [int(w) for w in letter_metrics]
        if len(widths) > 256:
            raise ValueError("expected at most 256 glyph metrics")
        self._widths = widths + [0] * (256 - len(widths))
        raw_glyphs = {}
        first_bounds = (0, 0)
        if _is_archive_id(directory_path):
            dir_hash = _resolve_dir_hash(directory_path.path)
            kind = int(directory_path.kind)
            for i in range(len(widths)):
                try:
                    w, h, bw, bh, rgba = _archive_texture(session, dir_hash, i, kind)
                except OSError:
                    continue
                raw_glyphs[i] = (w, h, rgba)
                if not first_bounds[0]:
                    first_bounds = (bw, bh)
        else:
            directory = _resolve_path(directory_path.path if isinstance(directory_path, ResourceId) else directory_path)
            for i in range(len(widths)):
                p = directory / f"{i}.dds"
                if not p.is_file():
                    p = directory / f"{i}.png"
                if not p.is_file():
                    continue
                w, h, bw, bh, rgba = _texture(str(p))
                raw_glyphs[i] = (w, h, rgba)
                if not first_bounds[0]:
                    first_bounds = (bw, bh)
        if not raw_glyphs:
            raise ValueError("no font glyphs loaded")
        # Shelf-pack all glyphs into one RGBA atlas so text draws batch into 1 mesh.
        max_w = max(w for w, _, _ in raw_glyphs.values())
        atlas_w = max(1, min(1024, max(max_w, 256)))
        placements = {}
        x = y = shelf_h = used_w = 0
        for i in sorted(raw_glyphs, key=lambda k: (-raw_glyphs[k][1], k)):
            w, h, _ = raw_glyphs[i]
            if x > 0 and x + w > atlas_w:
                x = 0
                y += shelf_h
                shelf_h = 0
            placements[i] = (x, y)
            x += w
            if x > used_w:
                used_w = x
            if h > shelf_h:
                shelf_h = h
        atlas_w = max(1, used_w)
        atlas_h = max(1, y + shelf_h)
        buf = bytearray(atlas_w * atlas_h * 4)
        glyphs = {}
        inv_w, inv_h = 1.0 / atlas_w, 1.0 / atlas_h
        for i, (w, h, rgba) in raw_glyphs.items():
            px0, py0 = placements[i]
            row_bytes = w * 4
            dst_stride = atlas_w * 4
            for row in range(h):
                src_off = row * row_bytes
                dst_off = (py0 + row) * dst_stride + px0 * 4
                buf[dst_off:dst_off + row_bytes] = rgba[src_off:src_off + row_bytes]
            glyphs[i] = (w, h, px0 * inv_w, py0 * inv_h, (px0 + w) * inv_w, (py0 + h) * inv_h)
        self._atlas = (atlas_w, atlas_h, bytes(buf), _alloc_tex_id())
        self._glyphs = glyphs
        seq = Sequence(directory_path, tuple(sorted(glyphs)))
        seq.bounding_box = vec2(*first_bounds)
        self._sequence = seq

    def setText(self, text):
        self._codes = str(text).split("\0", 1)[0].encode("cp1251", "replace")

    def setTextWidth(self, width):
        w = float(width)
        if not _math.isfinite(w) or w < 0:
            raise ValueError("invalid text width")
        self._width = w

    def enableCenterAlign(self):
        self._center_align = True

    def disableCenterAlign(self):
        self._center_align = False

    def update(self, dt):
        self.begin_update()
        try:
            seq = self._sequence
            if seq is not None and seq.visible and seq.opacity > 0 and self._codes:
                self._draw_text(seq)
            self.update_children(dt)
            self.update_sounds(dt)
        finally:
            self.end_update()

    def _draw_text(self, seq):
        # T2 applies glyph advances along the screen X axis after transforming
        # the origin. Keep the actual texture bounds for partial visibility.
        codes = self._codes
        widths = self._widths
        total = sum(widths[c] for c in codes)
        align = 0.0
        if self._center_align and self._width * 0.75 < total < self._width:
            align = (self._width - total) / len(codes)
        pos = seq._c_position
        px, py = pos.x, pos.y
        bb = seq._c_bounding_box
        bw, bh = bb.x, bb.y
        seq._quad = self._world_points_xy(((px, py), (px + bw, py), (px + bw, py + bh), (px, py + bh)))
        hflip, vflip = seq._c_horizontal_flip, seq._c_vertical_flip
        opacity, layer = seq._c_opacity, seq._c_layer
        aw, ah, atlas_rgba, atlas_id = self._atlas
        glyphs = self._glyphs
        viewport = _text_viewport
        draw = session._draw
        quads = {}
        offset = 0.0
        for c in codes:
            glyph = glyphs.get(c)
            if glyph is not None:
                w, h, u0, v0, u1, v1 = glyph
                qinfo = quads.get((w, h))
                if qinfo is None:
                    left, right = (px + w, px) if hflip else (px, px + w)
                    top, bottom = (py + h, py) if vflip else (py, py + h)
                    quad = self._world_points_xy(((left, top), (right, top), (right, bottom), (left, bottom)))
                    xs = (quad[0][0], quad[1][0], quad[2][0], quad[3][0])
                    ys = (quad[0][1], quad[1][1], quad[2][1], quad[3][1])
                    qinfo = (quad, min(xs), max(xs), min(ys), max(ys))
                    quads[(w, h)] = qinfo
                quad, x0, x1, y0, y1 = qinfo
                if viewport is None or (
                    x1 + offset > 0 and x0 + offset < viewport[0] and
                    y1 > 0 and y0 < viewport[1]
                ):
                    draw(
                        atlas_rgba, (aw, ah), [(qx + offset, qy) for qx, qy in quad],
                        opacity, layer, False, atlas_id, ((u0, v0), (u1, v0), (u1, v1), (u0, v1)),
                    )
            offset += widths[c] + align

    def _release(self):
        self._sequence = None
        self._atlas = None
        self._glyphs.clear()
        super()._release()


TextObject = TextRenderObject


__all__ = [name for name in list(globals()) if not name.startswith("_")]
