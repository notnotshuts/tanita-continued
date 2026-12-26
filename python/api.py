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
        self.enable_hack = False
        self._reversed = False
        self._route = []
        self._seg_len = []
        self._speeds = []
        self._passed_index = 0
        self._passed_dist = 0.0
        self._angle = None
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
            angle = _math.atan2(last_delta.y, last_delta.x)
            if self._angle is None:
                self._angle = obj.rotation - angle
            obj.rotation = angle + (self._angle if self.relative_rotation else 0)
        if (not self._reversed and self._passed_index >= n - 1) or (self._reversed and self._passed_index <= 0):
            self.detach()


def _iter_regions(regions):
    return regions.values() if isinstance(regions, dict) else regions


def _poly_data(region):
    pts = [region._world(q) for q in region]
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


def _segment_clear(ax, ay, bx, by, outer, blocks):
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
                if 1e-9 < t < 1.0 - 1e-9 and 1e-9 < u < 1.0 - 1e-9:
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
    for t0, t1 in zip(ts, ts[1:]):
        if t1 - t0 > 1e-9:
            tm = 0.5 * (t0 + t1)
            if not point_ok(ax + dx * tm, ay + dy * tm):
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


class PathFindRegion(Region):
    def __init__(self):
        super().__init__()
        self.block_regions = tanita2_dict()

    def is_point_inside(self, p):
        return super().is_point_inside(p) and not any(
            region.is_point_inside(p) for region in _iter_regions(self.block_regions))

    def find_path(self, a, b):
        from collections import deque
        result = Path()
        if not (_math.isfinite(a.x) and _math.isfinite(a.y) and _math.isfinite(b.x) and _math.isfinite(b.y)):
            return result
        if not self.is_point_inside(a) or not self.is_point_inside(b):
            return result
        outer = _poly_data(self)
        if outer is None:
            return result
        blocks = [d for r in _iter_regions(self.block_regions) if (d := _poly_data(r)) is not None]

        def clear(p, q):
            return _segment_clear(p.x, p.y, q.x, q.y, outer, blocks)

        if clear(a, b):
            result.push(a)
            result.push(b)
            return result
        step = 4
        goal = (round((b.x - a.x) / step), round((b.y - a.y) / step))
        todo = deque([(0, 0)])
        prev = {(0, 0): None}
        pts = {(0, 0): a}
        while todo and len(prev) <= 65536:
            cell = todo.popleft()
            cp = pts[cell]
            if abs(cell[0] - goal[0]) <= 1 and abs(cell[1] - goal[1]) <= 1 and clear(cp, b):
                chain = []
                cur = cell
                while cur is not None:
                    chain.append(pts[cur])
                    cur = prev[cur]
                chain.reverse()
                if chain[-1] != b:
                    chain.append(b)
                for p in _straighten(chain, clear):
                    result.push(p)
                break
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nxt = (cell[0] + dx, cell[1] + dy)
                if nxt in prev:
                    continue
                np = a + vec2(nxt[0] * step, nxt[1] * step)
                if _point_in_poly(np.x, np.y, outer) and not any(_point_in_poly(np.x, np.y, blk) for blk in blocks) and clear(cp, np):
                    prev[nxt] = cell
                    pts[nxt] = np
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
