"""Run against the native extension with FFmpeg on PATH."""
import gc
import weakref
from pathlib import Path
import Tanita2 as t


def test_voice():
    obj = t.GameObject()
    clip = str(Path(__file__).resolve().parents[1] / "demo/switch.wav")
    obj.add_sound("switch", t.ResourceId(clip, t.ResourceType.RESOURCE_TYPE_WAV))
    s = obj.sounds["switch"]
    assert s.frames == 6000 and s.volume == 0
    s.volume = 100
    s.nonpositionable = True
    s.play()
    reference = t.mix_audio(s.frames)
    assert max(reference) > 0.1 and s.is_over and not s.is_playing
    s.play()
    assert t.mix_audio(100) == reference[:200]
    s.stop()
    assert not any(t.mix_audio(100))
    s.play()
    t.pause()
    assert not any(t.mix_audio(100))
    t.resume()
    assert t.mix_audio(100) == reference[200:400]
    assert not any(t.mix_audio(100)) and not s.is_playing
    s.prolonged = True
    s.play()
    t.set_sound_volume(50)
    assert t.mix_audio(100) == [x * 0.5 for x in reference[:200]]
    t.set_sound_volume(100)
    s.pan = 100
    s.rewind()
    s.play()
    out = t.mix_audio(100)
    assert not any(out[::2]) and out[1::2] == reference[1:200:2]
    s.pan = 0
    s.pitch = 2
    s.rewind()
    s.play()
    out = t.mix_audio(100)
    assert out[::2] == reference[:400:4]
    s.rewind()
    s.pitch = 1
    s.looped = True
    s.play()
    assert t.mix_audio(s.frames + 100) == reference + reference[:200]
    assert s.is_over and s.is_playing
    s.nonpositionable = False
    s.rewind()
    s.play()
    obj.position = t.vec2(1536, 384)
    obj.update_sounds(0)
    out = t.mix_audio(100)
    assert not any(out[::2])
    assert out[1::2] == [x * 0.5 for x in reference[1:200:2]]
    s.rewind()
    obj.add_music("bg", clip)
    music = obj.sounds["bg"]
    music.nonpositionable = True
    music.volume = 100
    music.play()
    t.set_music_volume(0)
    assert not any(t.mix_audio(100)) and music.is_playing
    s.play()
    obj._release()
    assert not s.is_playing and not music.is_playing
    weak = weakref.ref(s)
    del s
    gc.collect()
    assert weak() is None


if __name__ == "__main__":
    test_voice()
