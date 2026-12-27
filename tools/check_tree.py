"""Check Git's index for local files and broken relative Markdown links."""
from pathlib import Path, PurePosixPath
import re
import subprocess
from urllib.parse import unquote, urlsplit

tracked = set(subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")) - {""}
fixtures = {"crates/resources/tests/data/Resource.toc", "crates/resources/tests/data/Resource1.pak"}
private = {"agents.md", "handoff.md", "prompts.md", "devlog.md", "config.info", ".env"}
excluded = {".pak", ".toc", ".sav", ".dll", ".exe", ".pyd", ".pyc", ".so", ".dylib",
            ".zip", ".7z", ".map", ".pem", ".key", ".pfx", ".p12"}
errors = []
for name in sorted(tracked):
    path = PurePosixPath(name.lower())
    if name not in fixtures and (
        path.name in private or path.suffix in excluded or path.name.startswith(".env.")
        or path.parts[0] in {"data", "music", "video", "target"}
    ):
        errors.append(f"Unexpected game, private or generated file: {name}")
    if path.suffix != ".md":
        continue
    for target in re.findall(r'\]\(([^)\s]+)\)', Path(name).read_text(encoding="utf-8")):
        url = urlsplit(target)
        if url.scheme or url.netloc or not url.path:
            continue
        dest = (Path(name).parent / unquote(url.path)).resolve()
        if not dest.is_relative_to(Path.cwd()) or dest.relative_to(Path.cwd()).as_posix() not in tracked:
            errors.append(f"{name}: missing tracked link target {target}")
if errors:
    raise SystemExit("\n".join(errors))
print(f"Checked {len(tracked)} tracked files and relative Markdown links")
