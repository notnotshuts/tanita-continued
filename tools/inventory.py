"""Extract binding sites from the pinned C++ tree, including overloads."""
import re
import sys
from pathlib import Path

root = Path(sys.argv[1]) / "!refactor"
pattern = re.compile(r'(?:class_|enum_)<.*?>\s*\(\s*"([^"]+)"|(?:^|\.)\s*(def|def_readonly|def_readwrite|add_property|value)\(\s*"([^"]+)"|\.def\((self[^)]*|-self|init<[^>]*>\()')
print("# Регистрации Boost.Python\n")
print("Срез объявлений из !refactor. Номера относятся к версии T00. Перегрузки записаны отдельно. Наличие объявления не означает реализацию.\n")
for source in sorted(root.rglob("*.cpp")):
    lines = source.read_text(encoding="cp1251", errors="replace").splitlines()
    current = None
    entries = []
    for i, line in enumerate(lines, 1):
        line = line.split("//")[0].strip()
        match = pattern.search(line)
        if not match:
            continue
        cls, kind, name, op = match.groups()
        if cls:
            current = cls
        if line.startswith("def("):
            current = None
        member = cls or ".".join(filter(None,[current,name or op]))
        entries.append(f"|{i}|`{member}`|{kind or ('type' if cls else 'operator/init')}|")
    if entries:
        print(f"## {source.relative_to(root)}\n\n|Строка|Имя|Регистрация|\n|---|---|---|")
        print(*entries, sep="\n")
        print()
