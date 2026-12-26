# Adapted from Lib/World/Core/Timer.py
# Copyright (c) 2025 Evgenii Zhirnov. MIT, see docs/LICENSE.upstream.
from weakmethod import WeakMethod


class Timer:
    def __init__(self):
        self.reset()

    def reset(self):
        from Core import messages
        self.timers = []
        self.paused = False
        messages.register("Timer", self, "Environment")

    def end_unload_location(self, location_name=None):
        self.reset()

    def on_message(self, msg_id, *args, **kwargs):
        if msg_id in ("Pause", "Resume"):
            self.paused = msg_id == "Pause"
            return True

    def append(self, period, handler, id=None):
        if period < 0 or not callable(handler):
            raise ValueError("Invalid timer parameters")
        self.timers.append([period, WeakMethod(handler), id])

    def __delitem__(self, id):
        for i, timer in enumerate(self.timers):
            if timer[2] == id:
                del self.timers[i]
                return

    def has_key(self, id):
        return any(timer[2] == id for timer in self.timers)

    def update(self, dt):
        if not self.paused:
            self.on_update(dt)

    def on_update(self, dt):
        for timer in self.timers[:]:
            if timer not in self.timers:
                continue
            timer[0] -= dt
            if timer[0] <= 0:
                self.timers.remove(timer)
                timer[1]()
