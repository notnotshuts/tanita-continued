"""Python conveniences built over native Tanita2 types."""
import math as _math
from pathlib import Path as _Path
import weakref as _weakref
from enum import IntEnum as _IntEnum

session = Session()
_voices = _weakref.WeakSet()


def mix_audio(frames):
    """Return interleaved stereo PCM for the host, at 48 kHz."""
    return _mix_audio(session, list(_voices), frames)

pause = session.pause
resume = session.resume
quit_game = session.quit_game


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
        self.path = path
        self.kind = ResourceType(kind)


class State:
    def __init__(self, sequence, on_enter=None, on_update=None, on_exit=None, link=None):
        self.sequence = sequence
        self.on_enter = on_enter or empty_function
        self.on_update = on_update or empty_function
        self.on_exit = on_exit or empty_function
        self.link = link or empty_function


class tanita2_dict(dict):
    def has_key(self, key):
        return key in self

    def iterkeys(self):
        return iter(self)

    def iteritems(self):
        return iter(self.items())

    def itervalues(self):
        return iter(self.values())

    def swap(self, a, b):
        self[a], self[b] = self[b], self[a]

    def push_front(self, key, value):
        self.pop(key, None)
        rest = list(self.items())
        self.clear()
        self[key] = value
        self.update(rest)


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
        if obj.parent is not None:
            raise ValueError("object already attached")
        if key in self:
            del self[key]
        super().__setitem__(key, obj)
        obj._parent = self.owner

    def __delitem__(self, key):
        self[key]._parent = None
        super().__delitem__(key)

    def clear(self):
        for key in list(self):
            del self[key]


class GameObject:
    def __init__(self):
        self._parent = None
        self.objects = objects_dict(self)
        self.sounds = tanita2_dict()
        self.position = vec2(0, 0)
        self.scale = vec2(1, 1)
        self.rotation = 0

    @property
    def parent(self):
        return self._parent() if self._parent else None

    @property
    def absolute_rotation(self):
        return self.rotation + (self.parent.absolute_rotation if self.parent is not None else 0)

    def _world(self, p):
        c, s = _math.cos(self.rotation), _math.sin(self.rotation)
        x, y = p.x * self.scale.x, p.y * self.scale.y
        q = self.position + vec2(c*x-s*y, s*x+c*y)
        return self.parent._world(q) if self.parent is not None else q

    @property
    def absolute_position(self):
        return self._world(vec2(0, 0))

    def update_children(self, dt):
        for child in list(self.objects.values()):
            child.update(dt)

    def _add_voice(self, name, path, music):
        if isinstance(path, ResourceId):
            path = path.path
        if not isinstance(path, (str, bytes)) and not hasattr(path, "__fspath__"):
            raise ValueError("sound requires a direct file path")
        sound = _load_sound(path, music)
        if name in self.sounds:
            self.sounds[name].rewind()
        self.sounds[name] = sound
        _voices.add(sound)

    def add_sound(self, name, path):
        self._add_voice(name, path, False)

    def add_music(self, name, path):
        self._add_voice(name, path, True)

    def add_streaming_sound(self, name, path):
        # The legacy registration aliases the same loadSound operation.
        self._add_voice(name, path, False)

    def update_sounds(self, dt):
        for sound in self.sounds.values():
            sound.position = self.absolute_position
            sound.render()

    def update(self, dt):
        self.update_children(dt)
        self.update_sounds(dt)

    def _release(self):
        for obj in list(self.objects.values()):
            obj._release()
        self.objects.clear()
        for sound in self.sounds.values():
            sound.rewind()
        self.sounds.clear()


class Point(GameObject):
    def bezier(self, points, k):
        a = list(points)
        while len(a) > 1:
            a = [x*(1-k) + y*k for x, y in zip(a, a[1:])]
        return a[0] if a else vec2(0, 0)


class PointContainer(GameObject, list):
    push = list.append

    def load(self, path):
        if isinstance(path, ResourceId):
            path = path.path
        self.extend(_points(path))


class Region(PointContainer):
    def is_point_inside(self, p):
        return _inside([self._world(q) for q in self], p)

    def is_inside(self, obj):
        return self.is_point_inside(obj.absolute_position)


class AnimatedObject(GameObject):
    def __init__(self):
        super().__init__()
        self.states = tanita2_dict()
        self.sequences = tanita2_dict()
        self._state = None

    @property
    def state(self):
        return self._state

    @state.setter
    def state(self, name):
        target = self.states[name]
        if self._state is not None:
            self.states[self._state].on_exit()
        self._state = name
        target.parent = _weakref.proxy(self)
        if target.sequence is not None:
            seq = self.sequences[target.sequence]
            seq.frame = 0
            seq.play()
        target.on_enter()

    def add_sequence(self, name, path, frames, compressed=True):
        seq = Sequence(path, frames)
        if isinstance(path, ResourceId):
            path = path.path
        if isinstance(path, (str, _Path)) and _Path(path).is_dir():
            seq.load_frames(_Path(path))
        self.sequences[name] = seq

    add_large_sequence = add_sequence

    def update(self, dt):
        self.update_sounds(dt)
        if self._state is not None:
            current = self.states[self._state]
            nxt = current.link()
            if nxt is not None and nxt != self._state:
                self.state = nxt
            current.on_update(dt)
            if current.sequence:
                self.sequences[current.sequence].render(dt, self)
        self.update_children(dt)


class Sequence:
    def __init__(self, path, frames):
        self.path = path
        self.frames = tuple(range(frames)) if isinstance(frames, int) else tuple(frames)
        if not self.frames:
            raise ValueError("empty sequence")
        self._images = ()
        self.position = vec2(0, 0)
        self.bounding_box = vec2(0, 0)
        self.opacity = 1.0
        self.horizontal_flip = self.vertical_flip = False
        self._quad = None
        self.frame = 0
        self.fps = 24
        self.looped = self.reversed = False
        self.is_playing = self.is_over = False
        self._phase = 0

    @property
    def frame_count(self):
        return len(self.frames)

    def play(self):
        self.is_playing = True
        self.is_over = False

    def stop(self):
        self.is_playing = False
        self._phase = 0

    def load_frames(self, directory):
        images, total = [], 0
        for index in self.frames:
            if not isinstance(index, int) or index < 0:
                raise ValueError("expected nonnegative frame indices")
            path = directory / f"{index}.dds"
            if not path.is_file():
                path = directory / f"{index}.png"
            image = _texture(str(path))
            total += len(image[2])
            if total > 64 << 20:
                raise ValueError("sequence exceeds 64 MiB")
            images.append(image)
        self._images = tuple(images)
        self.bounding_box = vec2(*images[0][:2])

    def _submit(self, image, owner):
        w, h, rgba = image
        left, right = 0, self.bounding_box.x
        top, bottom = 0, self.bounding_box.y
        if self.horizontal_flip:
            left, right = right, left
        if self.vertical_flip:
            top, bottom = bottom, top
        points = []
        for x, y in ((left, top), (right, top), (right, bottom), (left, bottom)):
            p = self.position + vec2(x, y)
            if owner is not None:
                p = owner._world(p)
            points.append((p.x, p.y))
        self._quad = points
        session._draw(rgba, (w, h), points, self.opacity)

    def is_inside(self, point):
        if not self._quad:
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
        if self.is_playing:
            self._phase += dt * self.fps
            steps = int(self._phase)
            self._phase -= steps
            self.frame += -steps if self.reversed else steps
            self.is_over = not 0 <= self.frame < self.frame_count
            if self.looped:
                self.frame %= self.frame_count
            elif self.is_over:
                self.frame = 0 if self.reversed else self.frame_count - 1
                self.stop()
        if self._images:
            self._submit(self._images[self.frame], owner)
        return self.frames[self.frame]


class Location(GameObject):
    def __init__(self):
        super().__init__()
        self.name = ""
        self.width, self.height = 960, 540

    def on_update(self, dt):
        self.update(dt)


class KeyPoint:
    def __init__(self, index=0, speed=0.0):
        self.index, self.speed = index, speed
        self._reached = False

    @property
    def reached(self):
        return self._reached


class KeyPointList(tanita2_dict):
    def __setitem__(self, name, key):
        if not isinstance(key, KeyPoint):
            raise TypeError("expected KeyPoint")
        super().__setitem__(name, key)


class Path(PointContainer):
    def __init__(self):
        super().__init__()
        self._keys = KeyPointList()
        self.affect_position = self.affect_rotation = True
        self.relative_movement = self.relative_rotation = True
        self.reversed = False
        self.detach()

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

    def attach(self, obj):
        self.detach()
        if obj is None or not self:
            return
        self._route = list(reversed(self)) if self.reversed else list(self)
        self._target = _weakref.ref(obj)
        self._segment = 0
        self._distance = 0.0
        self._angle = None
        self._offset = obj.position - self[0]
        self._speeds = {}
        for key in self._keys.values():
            if not 0 <= key.index < len(self) or not _math.isfinite(key.speed) or key.speed < 0:
                raise ValueError("invalid path key point")
            self._speeds[key.index] = key.speed
            key._reached = key.index == (len(self)-1 if self.reversed else 0)
        if self.affect_position:
            obj.position = (self._offset + self._route[0] if self.relative_movement
                            else self._world(self._route[0]))
        self.play()

    def update(self, dt):
        obj = self._target() if self._target else None
        if obj is None:
            self.detach()
        if not self._playing:
            return
        if not _math.isfinite(dt) or dt < 0:
            raise ValueError("invalid path step")
        for key in self._keys.values():
            key._reached = False
        while self._segment + 1 < len(self._route):
            i = self._segment
            a, b = self._route[i:i+2]
            delta = b-a
            length = _math.hypot(delta.x, delta.y)
            index = len(self._route)-1-i if self.reversed else i
            speed = self._speeds.get(max((j for j in self._speeds if j <= index), default=-1), 0)
            if not speed and length:
                return
            used = min(dt, (length-self._distance)/speed) if length else 0
            self._distance += used*speed
            dt -= used
            if length:
                p = a + delta*(self._distance/length)
                if self.affect_position:
                    obj.position = self._offset + p if self.relative_movement else self._world(p)
                if self.affect_rotation:
                    angle = _math.atan2(delta.y, delta.x)
                    if self._angle is None:
                        self._angle = obj.rotation-angle
                    obj.rotation = angle + (self._angle if self.relative_rotation else 0)
            if self._distance + 1e-6 < length:
                return
            self._segment += 1
            self._distance = 0
            for key in self._keys.values():
                if key.index == index + (-1 if self.reversed else 1):
                    key._reached = True
            if dt <= 0:
                break
        if self._segment+1 >= len(self._route):
            self.detach()


class PathFindRegion(Region):
    def __init__(self):
        super().__init__()
        self.block_regions = tanita2_dict()

    def is_point_inside(self, p):
        return super().is_point_inside(p) and not any(
            region.is_point_inside(p) for region in self.block_regions.values())

    def find_path(self, a, b):
        from collections import deque
        result = Path()
        if not self.is_point_inside(a) or not self.is_point_inside(b):
            return result
        step = 4
        goal = (round((b.x-a.x)/step), round((b.y-a.y)/step))
        def point(cell):
            return a + vec2(cell[0]*step, cell[1]*step)
        todo = deque([(0,0)])
        prev = {(0,0): None}
        while todo and len(prev) <= 65536:
            cell = todo.popleft()
            if cell == goal:
                result.push(b)
                while cell != (0,0):
                    cell = prev[cell]
                    result.push(point(cell))
                if len(result) == 1:
                    result.push(a)
                result.reverse()
                break
            for dx, dy in [(1,0),(-1,0),(0,1),(0,-1)]:
                nxt = (cell[0]+dx,cell[1]+dy)
                if nxt not in prev and (nxt == goal or self.is_point_inside(point(nxt))):
                    prev[nxt] = cell
                    todo.append(nxt)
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
    def __init__(self):
        super().__init__()
        self.sequence = None

    def load_image(self, path, compressed=True):
        if isinstance(path, ResourceId):
            path = path.path
        self.direct_load_image(path, compressed)

    def direct_load_image(self, path, compressed=True):
        w, h, rgba = _texture(str(path))
        self.sequence = Sequence(path, (rgba,))
        self.sequence.bounding_box = vec2(w, h)
        self.sequence._images = ((w, h, rgba),)

    def update(self, dt):
        if self.sequence is not None:
            return self.sequence.render(dt, self)

    def _release(self):
        self.sequence = None
        super()._release()
