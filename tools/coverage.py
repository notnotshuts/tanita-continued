"""Count exported names present at runtime. Does not verify signatures."""
from pathlib import Path
import re
import Tanita2

table = Path(__file__).resolve().parents[1] / "docs" / "EXPORTS.md"
names = re.findall(r"^\|\d+\|`([^`]+)`\|(?!operator/init)",table.read_text(),re.M)
missing = []
for name in names:
    obj = Tanita2
    for part in name.split("."):
        if not hasattr(obj, part):
            missing.append(name)
            break
        obj = getattr(obj, part)
print(f"{len(names)-len(missing)}/{len(names)} static names present")
if missing:
    raise SystemExit(", ".join(missing))
