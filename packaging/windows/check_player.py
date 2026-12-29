"""Exercise tanita-play.exe with an isolated synthetic scene."""
import argparse
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import wave

from PIL import Image

parser = argparse.ArgumentParser()
parser.add_argument("player", nargs="?", help="Path to tanita-play.exe")
parser.add_argument(
    "--runtime-dir",
    help="Copy an embedded runtime (tanita-play.exe, DLLs, CPython, FFmpeg, Mesa) into the test dir",
)
args = parser.parse_args()
if not args.player and not args.runtime_dir:
    parser.error("provide either a player executable path or --runtime-dir")

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    wav_path = root / "switch.wav"
    with wave.open(str(wav_path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(
            struct.pack(
                "<6000h",
                *(int(16000 * math.sin(2 * math.pi * 440 * i / 48000)) for i in range(6000)),
            )
        )
    wav = str(wav_path)
    if args.runtime_dir:
        src = Path(args.runtime_dir)
        for item in src.iterdir():
            dest = root / item.name
            if item.is_dir():
                shutil.copytree(item, dest)
            else:
                shutil.copy2(item, dest)
        player_exe = root / "tanita-play.exe"
    else:
        player_exe = Path(args.player).resolve()

    (root / "Data").mkdir()
    (root / "Data/Resource.toc").write_bytes(struct.pack("<II", 1, 0))
    (root / "Lib").mkdir()
    (root / "Lib/__init__.py").write_text("def configure(config): pass\n", encoding="utf8")
    (root / "tint.fx").write_text(
        """
sampler2D image;
float3 tint;
float4 shade(float2 tc:TEXCOORD0):COLOR {
    float4 c = tex2D(image,tc);
    return float4(c.rgb*tint,c.a);
}
technique Render { pass P { PixelShader = compile ps_2_0 shade(); } }
""",
        encoding="utf8",
    )
    (root / "Lib/engine.py").write_text(
        """
import Tanita2 as t
import os
scene = t.GameObject()
def on_init(arg):
    scene.add_sound('click', t.ResourceId(os.environ['TEST_WAV'], t.ResourceType.RESOURCE_TYPE_WAV))
    sound = scene.sounds['click']
    sound.volume = 100
    sound.nonpositionable = True
    sound.play()
    assert max(t.mix_audio(6000)) > 0.1
    sound.play()
def on_frame(dt, paused, pos, buttons):
    assert t.session._begin_effect('tint.fx', 'Render', {'tint': (1., .5, .25)})
    t.session._draw(bytes([200,160,80,255])*4, (2,2), [(0,0),(1024,0),(1024,768),(0,768)], 1.)
    t.session._end_effect()
""",
        encoding="utf8",
    )
    env = dict(
        os.environ,
        APPDATA=tmp,
        SDL_AUDIODRIVER="dummy",
        TEST_WAV=wav,
    )
    if args.runtime_dir:
        env.pop("PYTHONHOME", None)
        env.pop("PYTHONPATH", None)
    else:
        env["PYTHONPATH"] = tmp
    result = subprocess.run(
        [
            str(player_exe),
            tmp,
            "--frames",
            "60",
            "--bench",
            "--capture",
            "frame.png",
        ],
        cwd=root,
        env=env,
        timeout=90,
        stderr=subprocess.PIPE,
        text=True,
    )
    print(result.stderr, flush=True)
    assert "audio disabled" not in result.stderr and "bench frames=60 " in result.stderr
    with Image.open(root / "frame.png") as frame:
        rgb = frame.convert("RGB").getpixel((frame.width // 2, frame.height // 2))
        print("Frame", frame.size, "center RGB", rgb, flush=True)
        assert all(abs(x - y) <= 2 for x, y in zip(rgb, (200, 80, 20)))
    result.check_returncode()
