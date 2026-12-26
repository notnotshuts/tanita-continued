"""Python conveniences built over native Tanita2 types."""
import math as _math
import weakref as _weakref
from enum import IntEnum as _IntEnum

session = Session()
pause = session.pause
resume = session.resume
quit_game = session.quit_game


def set_sound_volume(value):
    session.volume(0, value)


def set_music_volume(value):
    session.volume(1, value)


def set_video_volume(value):
    session.volume(2, value)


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
        self.extend(vec2(x, y) for x, y in _points(path))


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
        self.sequences[name] = Sequence(path, frames)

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
                self.sequences[current.sequence].render(dt)
        self.update_children(dt)


class Sequence:
    def __init__(self, path, frames):
        self.path = path
        self.frames = tuple(range(frames)) if isinstance(frames, int) else tuple(frames)
        if not self.frames:
            raise ValueError("empty sequence")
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

    def render(self, dt):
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
        return self.frames[self.frame]


class Location(GameObject):
    def __init__(self):
        super().__init__()
        self.name = ""
        self.width, self.height = 960, 540

    def on_update(self, dt):
        self.update(dt)
