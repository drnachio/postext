"""Recreate only the eight and 108 recorded empty final lines for #2546."""
import json


def check(ok, *info):
    if not ok:
        raise ValueError(info)


def encoded(field, value):
    return ('"' + field + '":' + json.dumps(value, ensure_ascii=False, separators=(",", ":"))).encode()


def prior_terminal(lines, edges):
    if edges:
        keys = {f"{name}-{width}-right-best" for name in ("closed", "shy", "end")
                for width in ((23, 26, 32, 36) if name == "end" else (32, 36))}
    else:
        samples = ["plain", "strong", "lead", "link", "trailing", "words", "short", "foot", "separate"]
        keys = {f"{name}-{width}-{align}" for name in samples for width in (23, 26, 32, 36)
                for align in ("left", "center", "right")}
    restored = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        if key in keys:
            keys.remove(key)
            obs = row["observed"]
            name = key.split("-")[0]
            words = obs["words"].copy()
            ranges = obs["ranges"].copy()
            second = name in ("short", "foot", "separate")
            index = len(words) - int(second)
            end = len(row["markdown"].split("\n")[0])
            check(all(t for _, t in words), key, "unexpected empty line")
            check(ranges[index-1][1] == end and words[index-1][0] == 0, key, "last word")
            if second:
                check(words[index] == [int(name == "short"), "ink"], key, "following paragraph")
                if name == "foot":
                    words[index] = [1, "ink"]
            words.insert(index, [int(name == "short"), ""])
            ranges.insert(index, [end, end])
            previous = {"words": words, "ranges": ranges}
            if edges:
                y = 18 + index * 16
                previous["boxes"] = obs["boxes"] + [[18, y, 0, 16, y + 12.8]]
                previous["spacing"] = obs["spacing"] + [[None, None, 0]]
                if name == "end":
                    right = row["config"]["page"]["width"]["value"] - 18
                    check(obs["stops"] == [[right, 42], [right, 42]], key, "trimmed endpoint")
                    previous["stops"] = [[18, 58], [right, 42]]
            for field, value in previous.items():
                current = encoded(field, obs[field])
                check(line.count(current) == 1, key, field)
                line = line.replace(current, encoded(field, value))
        restored.append(line)
    check(not keys, "missing final-glue controls", keys)
    return b"".join(restored)
