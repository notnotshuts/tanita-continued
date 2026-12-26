import Tanita2 as t
from pathlib import Path


class Quest:
    def __init__(self, clip=None):
        self.world = t.session
        self.effects = t.GameObject()
        if clip is not None:
            self.effects.add_sound("switch", clip)
            switch = self.effects.sounds["switch"]
            switch.nonpositionable = True
            switch.volume = 55
            self.lens = t.AnimatedObject()
            directory = Path(clip).parent / "lens"
            if not directory.is_dir():
                raise FileNotFoundError(directory)
            self.lens.add_sequence("glint", directory, [0, 1, 2, 3, 2, 1])
            seq = self.lens.sequences["glint"]
            seq.looped, seq.fps = True, 6
            self.lens.states["ready"] = t.State("glint")
            self.lens.state = "ready"
            self.lens.scale = t.vec2(0.5, 0.5)
        self.prompt = "The ferry is lost in fog. Find the lens."
        self.history = []

    def step(self, dt, point):
        if point is not None:
            self.world.click(t.vec2(*point))
        self.world.advance(dt)
        sound = False
        while event := self.world.event():
            self.history.append(event)
            self.prompt = {
                "NeedLens": "The lamp is empty. Check the pier.",
                "PickedUp": "Lens recovered. Take it to the lighthouse.",
                "Installed": "Powering up the lamp...",
                "BeaconOn": "Signal received. The ferry is safe.",
            }[event]
            sound = True
        if sound and "switch" in self.effects.sounds:
            switch = self.effects.sounds["switch"]
            switch.rewind()
            switch.play()
        return self.prompt, sound

    def audio_block(self):
        switch = self.effects.sounds["switch"]
        self.effects.update_sounds(0)
        return t.mix_audio(switch.frames)

    def draw(self, dt, x, y):
        self.world.begin_frame()
        if self.world.state == "Dark":
            self.lens.position = t.vec2(300, 400)
        elif self.world.state == "Carrying":
            self.lens.position = t.vec2(x, y-33)
        else:
            return
        self.lens.update(dt)
