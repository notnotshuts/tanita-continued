# Ported from Evgenii Zhirnov/tanita2_editor_python (MIT, 2025) / Trickster Games (2007).
import weakref
import Tanita2

block_region_refs = []
walk_region_refs = []
z_region_client_refs = []


class Region(Tanita2.Region):
    def __init__(self):
        super().__init__()
        self.color = 0x6f0000ff
        self.cursor = 0
        self.reset()

    def set_cursor(self, cursor_state):
        self.cursor = cursor_state

    def process(self, cursor_object, clicked, pressed, released):
        self.over = self.is_inside(cursor_object)
        if self.over:
            self.enter = not self.__entered_before
            self.exit = False
            self.click, self.rclick, self.mclick = clicked
            self.press, self.rpress, self.mpress = pressed
            self.release, self.rrelease, self.mrelease = released
        else:
            self.enter = False
            self.exit = self.__entered_before
            self.release, self.rrelease, self.mrelease = self.press, self.rpress, self.mpress
            self.press = self.rpress = self.mpress = False
            self.click = self.rclick = self.mclick = False
        self.__entered_before = self.over

    def clear(self):
        is_over = self.over
        self.reset()
        self.exit = is_over

    def reset(self):
        self.over = False
        self.enter = False
        self.exit = False
        self.click = self.release = self.press = False
        self.rclick = self.rrelease = self.rpress = False
        self.mclick = self.mrelease = self.mpress = False
        self.__entered_before = False


class ZRegion(Tanita2.Region):
    def __init__(self):
        super().__init__()
        self.color = 0x55ff00ff

    def update(self, dt):
        super().update(dt)
        alive = []
        for ref in z_region_client_refs:
            character = ref()
            if character is None:
                continue
            alive.append(ref)
            if self.is_inside(character) and not character.is_inside_zregion:
                character.is_inside_zregion = True
                if character.parent is not None and hasattr(character.parent, "update_z_region"):
                    character.parent.update_z_region(character, dt)
        z_region_client_refs[:] = alive


class BlockRegion(Tanita2.Region):
    def __init__(self):
        super().__init__()
        self.color = 0x22000000
        self.is_active = True
        block_region_refs.append(weakref.ref(self))

    def enable(self):
        if not self.is_active:
            self.is_active = True
            for ref in walk_region_refs:
                walk = ref()
                if walk is not None:
                    walk.block_regions[str(id(self))] = self

    def disable(self):
        if self.is_active:
            self.is_active = False
            key = str(id(self))
            for ref in walk_region_refs:
                walk = ref()
                if walk is not None:
                    if isinstance(walk.block_regions, dict):
                        for k, v in list(walk.block_regions.items()):
                            if k == key or v is self:
                                del walk.block_regions[k]
                    elif self in walk.block_regions:
                        walk.block_regions.remove(self)


class WalkRegion(Tanita2.PathFindRegion):
    def __init__(self):
        super().__init__()
        self.color = 0x22ffff00
        walk_region_refs.append(weakref.ref(self))
