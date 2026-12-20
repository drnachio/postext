"""Find tracked ZIP projects with a template declaration or a page fence."""
import subprocess
import zipfile

paths = subprocess.check_output(["git", "ls-files", "-z", "*.postext"]).decode().split("\0")
for path in filter(None, paths):
    with zipfile.ZipFile(path) as book:
        for entry in book.namelist():
            if entry.lower().endswith((".json", ".md")):
                data = book.read(entry)
                if b"pageTemplates" in data or b"::::page" in data:
                    print(path)
                    break
