"""Generate a small original lens pickup region, radio burst and scope animation."""
from pathlib import Path
import math
import random
import struct
import subprocess
import wave

base = Path(__file__).parent
(base/"lens.rgn").write_bytes(b"RGN0"+struct.pack("<I8f",4,274,362,354,362,354,462,274,462))
rng = random.Random(147)
with wave.open(str(base/"switch.wav"),"wb") as w:
    w.setparams((1,2,48000,0,"NONE",""))
    w.writeframes(b"".join(struct.pack("<h",int(20000*rng.uniform(-1,1)*math.exp(-i/850))) for i in range(6000)))
with subprocess.Popen(["ffmpeg","-v","error","-y","-f","rawvideo","-pix_fmt","rgb24","-s","160x90","-r","24","-i","pipe:0","-c:v","libtheora","-q:v","7",str(base/"signal.ogv")],stdin=subprocess.PIPE) as encoder:
    for frame in range(48):
        pixels=bytearray()
        for y in range(-45,45):
            for x in range(-80,80):
                r=math.hypot(x,y)
                a=(frame*math.tau/48-math.atan2(y,x))%math.tau
                g=round(135*math.exp(-3*a)) if r<=43 else 0
                if any(abs(r-radius)<0.6 for radius in (13,28,43)) or (x*y==0 and r<43):
                    g=65
                if math.hypot(x+22,y+12)<3:
                    g=225
                pixels.extend((12+g//3,25+g,39+g//2))
        encoder.stdin.write(pixels)
if encoder.returncode:
    raise RuntimeError("video encoder failed")
