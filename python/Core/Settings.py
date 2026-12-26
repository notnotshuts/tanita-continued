"""JSON settings with the public fields of Lib/World/Core/Settings.py."""
# Copyright (c) 2025 Evgenii Zhirnov. MIT, see docs/LICENSE.upstream.
import json
from pathlib import Path
from tempfile import NamedTemporaryFile


class Settings:
    def __init__(self, path="Saves/settings.json"):
        self.file = Path(path)
        self.params = dict(transient_data={}, cleared_data={}, save_data=[],
                           steady_data=dict(music_volume=91, sound_volume=77))
        if self.file.exists():
            self.load()

    def __getattr__(self, name):
        try:
            return self.params[name]
        except KeyError:
            raise AttributeError(name) from None

    def __setattr__(self, name, value):
        if name in vars(self).get("params", {}):
            self.params[name] = value
        else:
            super().__setattr__(name, value)

    def load(self):
        with self.file.open("rb") as f:
            data = f.read(4_194_305)
        if len(data) > 4_194_304:
            raise ValueError("settings too large")
        values = json.loads(data)
        if not isinstance(values, dict) or any(
            not isinstance(values.get(key), type(value)) for key, value in self.params.items()
        ):
            raise ValueError("invalid settings")
        self.params.update({k: values[k] for k in self.params})

    def save(self):
        data = json.dumps(self.params, ensure_ascii=False, allow_nan=False).encode()
        if len(data) > 4_194_304:
            raise ValueError("settings too large")
        self.file.parent.mkdir(parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=self.file.parent, delete=False) as f:
            tmp = Path(f.name)
            try:
                f.write(data)
                f.close()
                tmp.replace(self.file)
            finally:
                tmp.unlink(missing_ok=True)
