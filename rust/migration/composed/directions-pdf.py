"""Report content order and independent reader behavior for the mixed session PDF."""
import json
from pathlib import Path
import re
import subprocess
import sys
import pymupdf

path = Path(sys.argv[1])
word = "السلام"
with pymupdf.open(path) as book:
    page = book[0]
    content = page.read_contents()
    spans = [bytes.fromhex(v.decode()).decode("utf-16")
             for v in re.findall(rb"/ActualText <([a-fA-F0-9]+)>", content)]
    actual = page.get_text()
    glyphs = page.get_text(flags=pymupdf.TEXT_IGNORE_ACTUALTEXT)
    fonts = len(page.get_fonts())
poppler = subprocess.run(["pdftotext", "-v"], check=True, capture_output=True, text=True).stderr.splitlines()[0]
observations = {"MuPDF": actual, "MuPDF without replacements": glyphs}
for flag in ("-raw", "-layout"):
    observations["Poppler " + flag] = subprocess.check_output(["pdftotext", flag, str(path), "-"]).decode()
print(json.dumps(dict(bytes=path.stat().st_size, fonts=fonts, spans=spans, mupdf=pymupdf.__version__,
                      poppler=poppler, text=observations,
                      logical={k: word in v for k, v in observations.items()}), ensure_ascii=False))
# A result fails this reader check even when its marked text and
# font maps pass. Keep each output for independent inspection.
raise SystemExit(int(spans != [word] or any(word not in v or "本。" not in v for v in observations.values())))
