"""Python conveniences built over native Tanita2 types."""
from collections import OrderedDict as _OrderedDict
import gc as _gc
import heapq as _heapq
import math as _math
from pathlib import Path as _Path
import random as _random
from types import MappingProxyType as _MappingProxyType
import weakref as _weakref
from enum import IntEnum as _IntEnum

session = Session()
_voices = _weakref.WeakSet()
_videos = _weakref.WeakSet()
_UPDATE_STACK = []
_NO_DYN = object()
_last_debug_path = []
_mod_dirs = []
_hd_fonts = False


def set_mod_dirs(dirs):
    global _mod_dirs
    _mod_dirs = [str(d) for d in dirs]
    session.set_mod_dirs(_mod_dirs)


def set_hd_fonts(enabled):
    global _hd_fonts
    _hd_fonts = bool(enabled)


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
    _FONT_CACHE.clear()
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
    if not p.is_absolute():
        parts = raw.split("/")
        for m in reversed(_mod_dirs):
            cand = _Path(m) / p
            if cand.exists():
                return cand
            ci = _resolve_ci(m, parts)
            if ci is not None:
                return ci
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


_PROTECTED_ATTRS = frozenset((
    "objects", "sounds", "position", "scale", "rotation", "name",
    "states", "sequences", "is_inside_zregion", "sequence",
    "width", "height", "block_regions",
    "enable_hack", "affect_position", "affect_rotation",
    "relative_movement", "relative_rotation",
))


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
    __slots__ = ("__dict__", "sequence", "_c_on_enter", "_c_on_update", "_c_on_exit", "_c_link", "parent")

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
        self.parent = None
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
        self._items_cache = None

    def _reorder(self, keys):
        self._items_cache = None
        super()._reorder(keys)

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
        obj.name = key
        try:
            construct = getattr(obj, "construct", None)
            if previous is None and callable(construct):
                construct()
        except BaseException:
            obj._parent = None
            raise
        if key in self:
            self._detach(key)
        self._items_cache = None
        super().__setitem__(key, obj)

    def _detach(self, key):
        obj = self[key]
        if obj.parent is self.owner() and not getattr(obj, "_updating", False):
            if not any(k != key and v is obj for k, v in self.items()):
                obj._parent = None

    def __delitem__(self, key):
        self._detach(key)
        self._items_cache = None
        super().__delitem__(key)

    def pop(self, key, *args):
        if key in self:
            self._items_cache = None
        return super().pop(key, *args)

    def popitem(self):
        self._items_cache = None
        return super().popitem()

    def update(self, *args, **kwargs):
        self._items_cache = None
        return super().update(*args, **kwargs)

    def setdefault(self, key, default=None):
        if key not in self:
            self._items_cache = None
        return super().setdefault(key, default)

    def clear(self):
        self._items_cache = None
        for key in list(self):
            del self[key]


class objects_dict_with_nodes(objects_dict):
    def __setitem__(self, key, obj):
        super().__setitem__(key, obj)


class GameObject:
    __slots__ = (
        "__dict__",
        "__weakref__",
        "objects",
        "sounds",
        "position",
        "scale",
        "rotation",
        "name",
        "_parent",
        "_dyn_parent",
        "_updating",
        "_effect",
        "_effect_enabled",
        "_effect_active",
        "_effect_technique",
        "_effect_params",
    )

    def __delattr__(self, name):
        if name in _PROTECTED_ATTRS and name not in self.__dict__:
            raise AttributeError(name)
        object.__delattr__(self, name)

    def __init__(self):
        self._parent = None
        self._dyn_parent = _NO_DYN
        self._updating = False
        self.name = ""
        self.objects = objects_dict(self)
        self.sounds = tanita2_dict()
        self.position = vec2(0, 0)
        self.scale = vec2(1, 1)
        self.rotation = 0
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

    def _world_xy(self, x, y):
        node = self
        gw = GameObject._world
        no_dyn = _NO_DYN
        rad_fn = _math.radians
        cos_fn = _math.cos
        sin_fn = _math.sin
        q = vec2(x, y)
        while node is not None:
            if type(node)._world is not gw:
                return node._world(q)
            pos = node.position
            scale = node.scale
            sx, sy = scale.x, scale.y
            angle = node.rotation
            if angle == 0 and sx == 1 and sy == 1:
                q = pos + q
            else:
                rad = rad_fn(angle)
                c, s = cos_fn(rad), sin_fn(rad)
                xs, ys = q.x * sx, q.y * sy
                q = pos + vec2(c * xs - s * ys, s * xs + c * ys)
            dyn = node._dyn_parent
            parent_ref = node._parent if dyn is no_dyn else dyn
            node = parent_ref() if parent_ref is not None else None
        return q

    def _world(self, p):
        return self._world_xy(p.x, p.y)

    def _world_points(self, points):
        # Share lookups across vertices, retaining vec2 rounding at every parent.
        # Nothing survives this call, so in-place mutations need no invalidation.
        node = self
        gw = GameObject._world
        while node is not None:
            if type(node)._world is not gw:
                return [node._world(p) for p in points]
            pos, scale, angle = node.position, node.scale, node.rotation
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
        no_dyn = _NO_DYN
        ox = oy = 0.0
        while node is not None:
            if type(node)._world is not gw:
                if ox != 0.0 or oy != 0.0:
                    points = [(x + ox, y + oy) for x, y in points]
                return [(q.x, q.y) for q in (node._world(vec2(x, y)) for x, y in points)]
            pos = node.position
            scale = node.scale
            sx, sy = scale.x, scale.y
            angle = node.rotation
            if angle == 0 and sx == 1 and sy == 1:
                ox += pos.x
                oy += pos.y
            else:
                if ox != 0.0 or oy != 0.0:
                    points = [(x + ox, y + oy) for x, y in points]
                    ox = oy = 0.0
                px, py = pos.x, pos.y
                rad = rad_fn(angle)
                c, s = cos_fn(rad), sin_fn(rad)
                points = [(px + c * (x * sx) - s * (y * sy), py + s * (x * sx) + c * (y * sy))
                          for x, y in points]
            dyn = node._dyn_parent
            parent_ref = node._parent if dyn is no_dyn else dyn
            node = parent_ref() if parent_ref is not None else None
        if ox != 0.0 or oy != 0.0:
            return [(x + ox, y + oy) for x, y in points]
        return points

    def _world_rect_xy(self, left, top, right, bottom):
        node = self
        gw = GameObject._world
        no_dyn = _NO_DYN
        ox = oy = 0.0
        while node is not None:
            if type(node)._world is not gw:
                return self._world_points_xy(((left, top), (right, top), (right, bottom), (left, bottom)))
            scale = node.scale
            if node.rotation != 0 or scale.x != 1 or scale.y != 1:
                return self._world_points_xy(((left, top), (right, top), (right, bottom), (left, bottom)))
            pos = node.position
            ox += pos.x
            oy += pos.y
            dyn = node._dyn_parent
            parent_ref = node._parent if dyn is no_dyn else dyn
            node = parent_ref() if parent_ref is not None else None
        l, r = left + ox, right + ox
        t, b = top + oy, bottom + oy
        return [(l, t), (r, t), (r, b), (l, b)]

    @property
    def absolute_position(self):
        return self._world_xy(0.0, 0.0)

    def update_children(self, dt):
        objs = self.objects
        if not objs:
            return
        items = getattr(objs, "_items_cache", None)
        if items is None:
            items = tuple(objs.items())
            if isinstance(objs, objects_dict):
                objs._items_cache = items
        objs_get = objs.get
        for key, child in items:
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
        sounds = self.sounds
        if not sounds:
            return
        for sound in sounds.values():
            if not sound.is_playing:
                continue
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

    def _xy_points(self):
        return [(q.x, q.y) for q in self._pts]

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
        if not self._pts:
            return False
        pts = self._world_points_xy(self._xy_points())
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
    __slots__ = ("states", "sequences", "_state", "is_inside_zregion")

    def __init__(self):
        # The native constructor always initializes GameObject, even when a
        # script inserts a non-cooperative mixin between the two bases.
        GameObject.__init__(self)
        self.states = tanita2_dict()
        self.sequences = tanita2_dict()
        self._state = None
        self.is_inside_zregion = False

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
            if self.is_inside_zregion:
                self.is_inside_zregion = False
                st = self._state
                if st is not None:
                    seq_name = self.states[st].sequence
                    if seq_name:
                        self.sequences[seq_name]._update_quad(self)
                self.update_children(dt)
                return
            if self.sounds:
                self.update_sounds(dt)
            st = self._state
            if st is not None:
                current = self.states[st]
                nxt = current._c_link()
                if nxt and nxt != st:
                    self.state = nxt
                # The native update retains the state captured before link().
                current._c_on_update(dt)
                seq_name = current.sequence
                if seq_name:
                    self.sequences[seq_name].render(dt, self)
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
_ARCHIVE_GLOBAL_BUDGET = 16 << 20
_FONT_CACHE = {}


class _ArchiveCache:
    """Global bounded LRU cache of decoded archive RGBA frames."""
    def __init__(self):
        self._items = _OrderedDict()
        self._bounds = {}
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
            evicted_key, evicted = self._items.popitem(last=False)
            self._bounds.pop(evicted_key, None)
            self.used_bytes -= len(evicted[2])
        self._items[key] = item
        self.used_bytes += size

    def clear(self):
        self._items.clear()
        self._bounds.clear()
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
            w, h, bw, bh, fmt, data, is_mod = _archive_texture_hd(session, self.directory, index, self.kind)
            if len(data) > _ARCHIVE_IMAGE_LIMIT:
                raise ValueError("frame exceeds 64 MiB")
            item = (w, h, data, _alloc_tex_id(), fmt, (bw, bh) if is_mod else None)
            _ARCHIVE_CACHE.put(key, item, min(_ARCHIVE_GLOBAL_BUDGET, _ARCHIVE_IMAGE_LIMIT))
        self.image = item
        self.index = index
        return item


class Sequence:
    __slots__ = (
        "__dict__",
        "__weakref__",
        "path",
        "frames",
        "_images",
        "_frame_sounds",
        "_video_sound",
        "position",
        "bounding_box",
        "visible",
        "opacity",
        "layer",
        "horizontal_flip",
        "vertical_flip",
        "_quad",
        "_c_frame",
        "fps",
        "looped",
        "reversed",
        "is_playing",
        "is_over",
        "_phase",
    )

    def __init__(self, path, frames):
        self.path = path
        self.frames = tuple(range(frames)) if isinstance(frames, int) else tuple(frames)
        if not self.frames:
            raise ValueError("empty sequence")
        self._images = ()
        self._frame_sounds = {}
        self._video_sound = None
        self.position = vec2(0, 0)
        self.bounding_box = vec2(0, 0)
        self.visible = True
        self.opacity = 1.0
        self.layer = 0
        self.horizontal_flip = self.vertical_flip = False
        self._quad = None
        self._c_frame = 0
        self.fps = 24
        self.looped = self.reversed = False
        self.is_playing = self.is_over = False
        self._phase = 0.0

    @property
    def frame(self):
        return self._c_frame

    @frame.setter
    def frame(self, index):
        fc = len(self.frames)
        idx = int(index) % fc
        if self.reversed:
            idx = fc - 1 - idx
        self._c_frame = idx
        self.is_over = False
        self.is_playing = False
        self._phase = 0.0

    @property
    def frame_count(self):
        return len(self.frames)

    def play(self):
        self.is_playing = True
        self.is_over = False
        if self._video_sound is not None:
            self._video_sound.play()

    def stop(self):
        self.is_playing = False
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
            w, h, bw, bh, fmt, data, is_mod = _archive_texture_hd(session, dir_hash, index, kind)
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
                    _ARCHIVE_CACHE.put(
                        (dir_hash, index, kind),
                        (w, h, data, _alloc_tex_id(), fmt, (bw, bh) if is_mod else None),
                        budget,
                    )
                self._images = _ArchiveFrames(self.frames, dir_hash, kind)
                self.bounding_box = vec2(*first_bounds)
                return
            item = (w, h, data, _alloc_tex_id(), fmt, (bw, bh) if is_mod else None)
            seen[index] = item
            images.append(item)
        self._images = tuple(images)
        if first_bounds is not None:
            self.bounding_box = vec2(*first_bounds)

    def _corners(self, width, height, owner, position=None):
        base = self.position if position is None else position
        bx, by = base.x, base.y
        left, right = (bx + width, bx) if self.horizontal_flip else (bx, bx + width)
        top, bottom = (by + height, by) if self.vertical_flip else (by, by + height)
        if owner is not None:
            return owner._world_rect_xy(left, top, right, bottom)
        return [(left, top), (right, top), (right, bottom), (left, bottom)]

    def _update_quad(self, owner, position=None):
        bb = self.bounding_box
        self._quad = self._corners(bb.x, bb.y, owner, position)

    def _current_image(self, index=None):
        imgs = self._images
        if not imgs:
            return None
        f = self._c_frame if index is None else int(index)
        if not 0 <= f < len(imgs):
            return None
        img = imgs[f]
        n = len(img)
        if n == 6:
            return img
        if n == 5:
            return (*img, None)
        if n == 4:
            return (*img, 0, None)
        return (*img, 0, 0, None)

    def _submit(self, image, owner, position=None, yuv=False):
        n = len(image)
        if n == 6:
            w, h, rgba, tex_id, fmt, draw_size = image
        elif n == 5:
            w, h, rgba, tex_id, fmt = image
            draw_size = None
        elif n == 4:
            w, h, rgba, tex_id = image
            fmt = 1 if yuv else 0
            draw_size = None
        else:
            w, h, rgba = image
            tex_id = 0
            fmt = 1 if yuv else 0
            draw_size = None
        bb = self.bounding_box
        # DDS padding belongs to the texture quad, not to the hit box.
        quad = self._corners(bb.x, bb.y, owner, position)
        self._quad = quad
        opacity = self.opacity
        if self.visible and opacity > 0:
            if draw_size is not None:
                quad = self._corners(draw_size[0], draw_size[1], owner, position)
            elif (w, h) != (bb.x, bb.y):
                quad = self._corners(w, h, owner, position)
            session._draw(rgba, (w, h), quad, opacity, self.layer, yuv, tex_id, None, fmt)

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
        self.is_over = False
        if self.is_playing and self.fps > 0:
            prev = self._c_frame
            phase = self._phase + dt * self.fps
            steps = int(phase)
            self._phase = phase - steps
            rev = self.reversed
            fc = len(self.frames)
            frame = prev + (-steps if rev else steps)
            is_over = not 0 <= frame < fc
            self.is_over = is_over
            if self.looped:
                self._c_frame = frame % fc
            elif is_over:
                self._c_frame = 0 if rev else fc - 1
                self.is_playing = False
                self._phase = 0.0
            else:
                self._c_frame = frame
            if self._video_sound is not None and self.is_playing:
                self._video_sound.render()
            if steps > 0 and self._frame_sounds:
                if self.looped:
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
        return self.frames[f]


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
        self.is_over = False
        if self.is_playing:
            if self.fps > 0:
                self._phase += dt * self.fps
                steps = int(self._phase)
                self._phase -= steps
            else:
                steps = 0
            for _ in range(steps + int(self._image is None)):
                pixels = self._stream.next_frame()
                if pixels is None:
                    self.stop()
                    self.is_over = True
                    if self.looped:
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
    __slots__ = ("width", "height")

    def __init__(self):
        super().__init__()
        self.name = ""
        self.width = 960
        self.height = 540

    def on_update(self, dt):
        self.update(dt)

    def _release(self):
        super()._release()
        _gc.collect()


class KeyPoint:
    __slots__ = ("__dict__", "index", "speed", "_reached")

    def __init__(self, index=0, speed=0.0):
        self.index = index
        self.speed = speed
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
        "enable_hack",
        "affect_position",
        "affect_rotation",
        "relative_movement",
        "relative_rotation",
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

    def __iter__(self):
        return _PathIterator(self)

    def __init__(self):
        super().__init__()
        self._keys = KeyPointList()
        self.affect_position = self.affect_rotation = True
        self.relative_movement = self.relative_rotation = True
        self.enable_hack = False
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
    __slots__ = ("block_regions",)

    def __init__(self):
        super().__init__()
        self.block_regions = tanita2_dict()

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
        if len(self._pts) < 3:
            return result
        outer_pts = self._world_points_xy(self._xy_points())
        block_pts = []
        trapped_mask = []
        ax, ay = a.x, a.y
        for region in _iter_regions(self.block_regions):
            if len(region._pts) < 3:
                continue
            pts = region._world_points_xy(region._xy_points())
            inside = False
            px0, py0 = pts[-1]
            for px1, py1 in pts:
                if (py0 > ay) != (py1 > ay) and ax < (px1 - px0) * (ay - py0) / (py1 - py0) + px0:
                    inside = not inside
                px0, py0 = px1, py1
            if inside:
                owner = region.parent
                if owner is not None and owner.absolute_position == a:
                    continue
            block_pts.append(pts)
            trapped_mask.append(inside)
        pts = _find_path_native(outer_pts, block_pts, trapped_mask, ax, ay, b.x, b.y)
        global _last_debug_path
        _last_debug_path = list(pts)
        for rx, ry in pts:
            result.push(self._route_point(vec2(rx, ry)))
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
    __slots__ = ("sequence",)

    def __init__(self):
        super().__init__()
        self.sequence = None

    def load_image(self, path, compressed=True):
        if _is_archive_id(path):
            dir_hash = _resolve_dir_hash(path.path)
            kind = int(path.kind)
            key = (dir_hash, None, kind)
            cached = _ARCHIVE_CACHE.get(key)
            if cached is None:
                w, h, bw, bh, fmt, data, is_mod = _archive_texture_hd(session, dir_hash, None, kind)
                item = (w, h, data, _alloc_tex_id(), fmt, (bw, bh) if is_mod else None)
                _ARCHIVE_CACHE.put(key, item, min(_ARCHIVE_GLOBAL_BUDGET, _ARCHIVE_IMAGE_LIMIT))
                _ARCHIVE_CACHE._bounds[key] = (bw, bh)
            else:
                item = cached
                bw, bh = _ARCHIVE_CACHE._bounds.get(key, (item[0], item[1]))
            self.sequence = Sequence(path, (item[2],))
            self.sequence.bounding_box = vec2(bw, bh)
            self.sequence._images = (item,)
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


_HD_FONT_COLORS = {
    4116451600: (250, 232, 220, 255),
    4097831392: (62, 146, 62, 255),
    644593111: (66, 108, 158, 255),
}


class TextRenderObject(GameObject):
    __slots__ = ("_sequence", "_atlas", "_glyphs", "_widths", "_codes", "_width", "_center_align", "_font_hash", "_hd_cache")

    def __init__(self):
        super().__init__()
        self._sequence = None
        self._atlas = None
        self._glyphs = {}
        self._widths = [0] * 256
        self._codes = b""
        self._width = 0.0
        self._center_align = False
        self._font_hash = 0
        self._hd_cache = None

    @property
    def sequence(self):
        return self._sequence

    def loadFont(self, directory_path, letter_metrics):
        widths = [int(w) for w in letter_metrics]
        if len(widths) > 256:
            raise ValueError("expected at most 256 glyph metrics")
        self._widths = widths + [0] * (256 - len(widths))
        if _is_archive_id(directory_path):
            dir_hash = _resolve_dir_hash(directory_path.path)
            self._font_hash = dir_hash
            kind = int(directory_path.kind)
            font_key = ("archive", dir_hash, kind, tuple(widths))
            cached = _FONT_CACHE.get(font_key)
            if cached is not None:
                self._atlas, self._glyphs, first_bounds, sorted_keys = cached
                seq = Sequence(directory_path, sorted_keys)
                seq.bounding_box = vec2(*first_bounds)
                self._sequence = seq
                return
            raw_glyphs = {}
            first_bounds = (0, 0)
            for i in range(len(widths)):
                try:
                    w, h, bw, bh, rgba = _archive_texture(session, dir_hash, i, kind)
                except OSError:
                    continue
                raw_glyphs[i] = (w, h, rgba)
                if not first_bounds[0]:
                    first_bounds = (bw, bh)
        else:
            self._font_hash = 0
            directory = _resolve_path(directory_path.path if isinstance(directory_path, ResourceId) else directory_path)
            font_key = ("file", str(directory), tuple(widths))
            cached = _FONT_CACHE.get(font_key)
            if cached is not None:
                self._atlas, self._glyphs, first_bounds, sorted_keys = cached
                seq = Sequence(directory_path, sorted_keys)
                seq.bounding_box = vec2(*first_bounds)
                self._sequence = seq
                return
            raw_glyphs = {}
            first_bounds = (0, 0)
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
        glyphs = _MappingProxyType(glyphs)
        atlas = (atlas_w, atlas_h, bytes(buf), _alloc_tex_id())
        sorted_keys = tuple(sorted(glyphs))
        if len(_FONT_CACHE) >= 32:
            _FONT_CACHE.clear()
        _FONT_CACHE[font_key] = (atlas, glyphs, first_bounds, sorted_keys)
        self._atlas = atlas
        self._glyphs = glyphs
        seq = Sequence(directory_path, sorted_keys)
        seq.bounding_box = vec2(*first_bounds)
        self._sequence = seq

    def setText(self, text):
        if isinstance(text, bytes):
            self._codes = text.split(b"\0", 1)[0]
        else:
            self._codes = str(text).split("\0", 1)[0].encode("cp1251", "replace")
        self._hd_cache = None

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
        codes = self._codes
        widths = self._widths
        pos = seq.position
        px, py = pos.x, pos.y
        bb = seq.bounding_box
        bw, bh = bb.x, bb.y
        seq._quad = self._world_points_xy(((px, py), (px + bw, py), (px + bw, py + bh), (px, py + bh)))
        opacity, layer = seq.opacity, seq.layer
        draw = session._draw
        if _hd_fonts:
            # Strip leading invisible 0x95 spacer bytes used by Task Board centering.
            lead = 0
            while lead < len(codes) and codes[lead] == 149:
                lead += 1
            body = codes[lead:].decode("cp1251", "replace")
            if not body.strip():
                return
            lead_x = lead * widths[149]
            color = _HD_FONT_COLORS.get(self._font_hash, (245, 240, 230, 255))
            key = (body, color)
            cached = self._hd_cache
            if cached is None or cached[0] != key:
                rw, rh, rgba = _rasterize_hd_text(body, color, 34.0)
                cached = (key, rw, rh, rgba, _alloc_tex_id())
                self._hd_cache = cached
            _, rw, rh, rgba, tid = cached
            lw, lh = rw * 0.5, rh * 0.5
            x0, y0 = px + lead_x, py + 3.0
            quad = self._world_points_xy(((x0, y0), (x0 + lw, y0), (x0 + lw, y0 + lh), (x0, y0 + lh)))
            draw(rgba, (rw, rh), quad, opacity, layer, False, tid, None, 0)
            return
        # T2 applies glyph advances along the screen X axis after transforming
        # the origin. Keep the actual texture bounds for partial visibility.
        total = sum(widths[c] for c in codes)
        align = 0.0
        if self._center_align and self._width * 0.75 < total < self._width:
            align = (self._width - total) / len(codes)
        hflip, vflip = seq.horizontal_flip, seq.vertical_flip
        aw, ah, atlas_rgba, atlas_id = self._atlas
        glyphs = self._glyphs
        viewport = _text_viewport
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
        self._glyphs = {}
        self._hd_cache = None
        super()._release()


TextObject = TextRenderObject


__all__ = [name for name in list(globals()) if not name.startswith("_")]
