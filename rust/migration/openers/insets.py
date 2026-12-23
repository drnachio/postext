"""Audit inline object bounds, collapsed gaps and subsequent page geometry."""
from statement_pages import channels as layout, check, main


def channels(state):
    fields = layout(state)
    fields["objects"] = state["objects"]
    return fields


def coverage(key, host, direct, totals):
    for name, state in [("reference", host), ("direct", direct)]:
        check(state["objects"], key)
        totals[name + "Objects"] += len(state["objects"])
        totals[name + "Frames"] += len(state["boxes"])
        totals[name + "Pages"] += len(state["pages"])
    for a, b in zip(host["objects"], direct["objects"]):
        totals["sameIndex"] += int(a[2] == b[2])
        totals["samePage"] += int(a[:2] == b[:2])
        totals["sameBounds"] += int(a[-1] == b[-1])


if __name__ == "__main__":
    main("insets", 96, channels, coverage, __doc__)
