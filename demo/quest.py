import Tanita2 as t


class Quest:
    def __init__(self, clip=None):
        self.world = t.session
        self.effects = t.GameObject()
        if clip is not None:
            self.effects.add_sound("switch", clip)
            switch = self.effects.sounds["switch"]
            switch.nonpositionable = True
            switch.volume = 55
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
