"""Verify the IDML change against the historical compressed archive."""
from hashlib import sha256
from zipfile import ZipFile


def unchanged_parts(previous, current, expected, amounts):
    """Match every member after removing exactly one copy of each known error."""
    if sha256(previous.read_bytes()).hexdigest() != expected:
        raise ValueError(f"{previous} differs from the frozen starting archive")
    remaining = [f' RightIndent="{value}"'.encode() for value in amounts]
    with ZipFile(previous) as a, ZipFile(current) as b:
        if a.namelist() != b.namelist():
            raise ValueError(f"{current} changed the member list")
        for key in a.namelist():
            part = a.read(key)
            if key.endswith(".xml"):
                for attr in remaining.copy():
                    if attr in part:
                        part = part.replace(attr, b"", 1)
                        remaining.remove(attr)
            if part != b.read(key):
                raise ValueError(f"{current} contains an unrelated change in {key}")
    if remaining:
        raise ValueError(f"{current} did not remove {remaining}")
