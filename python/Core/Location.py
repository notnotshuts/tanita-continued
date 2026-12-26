# Ported from Evgenii Zhirnov/tanita2_editor_python (MIT, 2025) / Trickster Games (2007).
import Tanita2


class Location(Tanita2.Location):
    def __init__(self):
        super().__init__()
        self.width = 1024
        self.height = 768
        self.__backup_sounds = {}
        self.__enabled = True

    def on_message(self, msg_id, *args, **kwargs):
        if msg_id == "Disable":
            self.__enabled = False
            return True
        if msg_id == "Enable":
            self.__enabled = True
            return True
        if msg_id == "backupPlayingSounds":
            self.__backup_sounds = {}

            def stop_sound(obj):
                for child in obj.objects.values():
                    stop_sound(child)
                for snd in obj.sounds.values():
                    self.__backup_sounds[snd] = (snd.volume, snd.is_playing)
                    if snd.is_playing:
                        snd.stop()

            stop_sound(self)
            return True
        if msg_id == "restorePlayingSounds":
            for snd, (vol, was_playing) in self.__backup_sounds.items():
                snd.volume = vol
                if was_playing:
                    snd.play()
            self.__backup_sounds.clear()
            return True
        return False

    def on_update(self, dt):
        if self.__enabled:
            self.update(dt)
