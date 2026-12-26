import Tanita2 as t


class Quest:
    def __init__(self):
        self.world = t.Session()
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
        return self.prompt, sound
