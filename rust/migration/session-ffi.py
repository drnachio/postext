"""Replay the same byte requests through the published Python interface."""
import base64
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "packages/postext-python/src"))
from postext.session import Library, SessionError  # noqa: E402

library = Library(sys.argv[1])
suite = json.load(sys.stdin)
inputs = {key: base64.b64decode(value) for key, value in suite["inputs"].items()}
results = {}
for group, requests in suite["cases"].items():
    with library.session() as session:
        items = []
        for args in requests:
            cmd, raw = args[0], inputs[args[1]] if len(args) == 2 else b""
            try:
                reply = session.request(data=raw, **cmd)
                if isinstance(reply, bytes):
                    reply = {"base64": base64.b64encode(reply).decode("ascii")}
            except SessionError as exc:
                reply = {"failure": exc.code, "message": str(exc)}
            items.append(reply)
        results[group] = items
json.dump(results, sys.stdout, ensure_ascii=True, separators=(",", ":"), allow_nan=False)
