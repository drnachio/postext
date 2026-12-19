"""Enumerate the repository projects, every explicit edition plus the default."""
import json
from pathlib import Path
import subprocess
import zipfile

paths = subprocess.check_output(["git", "ls-files", "-z", "*.postext",
    "apps/web/public/presets/**/preset.json"]).decode().rstrip("\0").split("\0")
for name in paths:
    if name.endswith(".postext"):
        with zipfile.ZipFile(name) as f:
            entry = next(s for s in f.namelist() if s.split("/")[-1] == "preset.json")
            m = json.loads(f.read(entry).decode("utf-8-sig"))
    else:
        m = json.loads(Path(name).read_text(encoding="utf-8-sig"))
    locales = set(m.get("localized", {}))
    for key in ["chapters", "markdown"]:
        if isinstance(m.get(key), dict):
            locales.update(m[key])
    for request in [None, *sorted(locales - {m.get("locale")})]:
        print(json.dumps({"file": name, "request": request}))
