# Ported from Evgenii Zhirnov/tanita2_editor_python (MIT, 2025) / Trickster Games (2007).
import weakref
import Tanita2

CURSOR_NORMAL = 0
CURSOR_ACTIVE = 1
CURSOR_TAKE = 2
CURSOR_APPLY = 3
CURSOR_IGNORE = 4
CURSOR_GOTO = 5
CURSOR_TALK = 6


class Regions:
    def __init__(self):
        self.__enabled_groups = {}
        self.__disabled_groups = {}
        self.__regions = []
        self.__group_name = "Default"

    def change_load_group(self, name):
        self.__group_name = name
        self.refresh()

    def append(self, region, priority=0):
        ref = weakref.ref(region)
        name = self.__group_name
        target = self.__disabled_groups if name in self.__disabled_groups else self.__enabled_groups
        target.setdefault(name, []).append((ref, priority))
        self.refresh()

    def remove(self, region):
        for groups in (self.__enabled_groups, self.__disabled_groups):
            for items in groups.values():
                items[:] = [(ref, pr) for ref, pr in items if ref() is not None and ref() is not region]
        self.refresh()

    def enable(self, groups):
        group_set = set(groups)
        for name in list(self.__disabled_groups):
            if name in group_set:
                self.__enabled_groups[name] = self.__disabled_groups.pop(name)
        for name in list(self.__enabled_groups):
            if name not in group_set:
                self.__disabled_groups[name] = self.__enabled_groups.pop(name)
        self.refresh()

    def refresh(self):
        by_prio = {}
        for items in self.__enabled_groups.values():
            for ref, prio in items:
                rgn = ref()
                if rgn is None:
                    continue
                rgn.clear()
                by_prio.setdefault(prio, []).append(rgn)
        self.__regions = [(p, by_prio[p]) for p in sorted(by_prio)]

    def iter_regions(self):
        for _, group in self.__regions:
            yield from group


class Cursor(Tanita2.GameObject):
    def __init__(self):
        super().__init__()
        self.regions = Regions()
        self.state = CURSOR_NORMAL

    def append(self, region, priority=0):
        self.regions.append(region, priority)

    def remove(self, region):
        self.regions.remove(region)

    def process(self, clicked=(False, False, False), pressed=(False, False, False), released=(False, False, False)):
        matched = False
        self.state = CURSOR_NORMAL
        for region in self.regions.iter_regions():
            if matched:
                region.clear()
                continue
            region.process(self, clicked, pressed, released)
            if region.over:
                self.state = getattr(region, "cursor", CURSOR_ACTIVE)
                matched = True
