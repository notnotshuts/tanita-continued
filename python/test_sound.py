"""Run against the native extension with FFmpeg on PATH."""
import gc
import math
import struct
import subprocess
from tempfile import TemporaryDirectory
import wave
import weakref
from pathlib import Path
import Tanita2 as t


def _write_test_wav(path: Path) -> str:
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(
            struct.pack(
                "<6000h",
                *(int(16000 * math.sin(2 * math.pi * 440 * i / 48000)) for i in range(6000)),
            )
        )
    return str(path)


def test_voice():
    with TemporaryDirectory() as tmp:
        obj = t.GameObject()
        clip = _write_test_wav(Path(tmp) / "switch.wav")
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

        # T16: Streaming audio (WAV & Ogg)
        s_obj = t.GameObject()
        s_obj.add_streaming_sound("sw", clip)
        st = s_obj.sounds["sw"]
        st.volume = 100
        st.nonpositionable = True
        st.prolonged = True
        st.play()
        sblk = t.mix_audio(200)
        assert any(abs(v) > 1e-4 for v in sblk)
        st.stop()
        assert not any(t.mix_audio(100))
        st.play()
        assert any(abs(v) > 1e-4 for v in t.mix_audio(200))
        st.rewind()
        assert not st.is_playing
        st.looped = False
        st.play()
        for _ in range(12):
            t.mix_audio(1000)
            if st.is_over:
                break
        assert st.is_over and not st.is_playing
        # Game scripts (e.g. Location01_1 Plane) override instance attributes like rewind.
        called = []
        st.rewind = lambda: called.append(True)
        st.rewind()
        assert called == [True]

        ogg_path = Path(tmp) / "clip.ogg"
        xogg_path = Path(tmp) / "xclip.ogg"
        subprocess.run(
            ["ffmpeg", "-y", "-v", "error", "-i", clip, "-c:a", "libvorbis", str(ogg_path)],
            check=True,
        )
        xogg_path.write_bytes(b"x" + ogg_path.read_bytes())
        for key, path in (("og", ogg_path), ("xog", xogg_path)):
            s_obj.add_streaming_sound(key, str(path))
            og = s_obj.sounds[key]
            og.volume = 100
            og.nonpositionable = True
            og.prolonged = True
            og.looped = True
            og.play()
            pcm = t.mix_audio(512)
            assert len(pcm) == 1024 and any(abs(v) > 1e-4 for v in pcm)
            og.rewind()
        s_obj._release()


def test_video_sequence():
    import subprocess
    from tempfile import TemporaryDirectory
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "short.ogm"
        data = subprocess.check_output([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=64x48:rate=25",
            "-f", "lavfi", "-i", "sine=frequency=440", "-t", "0.4",
            "-c:v", "libtheora", "-c:a", "libvorbis", "-f", "ogg", "pipe:1",
        ])
        path.write_bytes(b"x" + data)
        obj = t.AnimatedObject()
        obj.add_video_sound_sequence("clip", str(path))
        seq = obj.sequences["clip"]
        assert seq.bounding_box == t.vec2(64, 48) and seq.fps == 25
        seq.play()
        seq.render(0)
        first = seq._image[2]
        assert len(first) == 64 * 48 * 4 and any(t.mix_audio(512))
        seq.render(0.2)
        assert seq.frame == 5 and seq._image[2] != first
        seq.render(0.3)
        assert seq.is_over and not seq.is_playing and not seq._video_sound.is_playing
        seq.play()
        seq.render(0)
        assert seq._image[2] == first
        t._stop_media()
        assert not seq.is_playing and seq._image is None


if __name__ == "__main__":
    test_voice()
    test_video_sequence()
