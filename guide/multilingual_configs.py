#!/usr/bin/env python3
"""Multilingual config builders for all 12 editions of Postext Guide v2.

Supports four script families on the same Postext corporate palette & 5-part structure:
- Latin LTR: es, en, ca, pt-BR, fr, de, it
- Wide-script LTR: el (Greek), ru (Russian) — WIDE_FACES + WIDE_COMIC_FACES
- Arabic RTL: ar — Amiri / Noto Kufi Arabic / IBM Plex Sans Arabic, kashida, right-bound
- CJK Vertical: zh-Hans (Noto Serif/Sans SC, Kaiming, GB), ja (Noto Serif/Sans JP, JLReq)

Strict v2 aesthetic rules across ALL 12 editions:
- Pure flat tonal callouts (ZERO AI-style thick top/side border stripes).
- Clean pure-white blank facing pages (NO partFacing colored bleed; always-odd openers).
- Centered/consistent folios on ALL content pages; unnumbered blank pages & covers.
- 5 parts (Part I Blue, Part II Gold, Part III Teal, Part IV Vermilion, Part V Indigo).
"""

from __future__ import annotations

import copy
from typing import Any

# Official HLS media cuts & durations (from packages/postext-sandbox/src/defaultResources/videos.ts)
VIDEO_CUTS = {
    "es": ("es", 137.12, 308.1),
    "en": ("en", 130.65, 312.48),
    "ca": ("ca", 129.35, 300.6),
    "pt-BR": ("pt", 136.57, 308.4),
    "fr": ("fr", 141.5, 299.78),
    "de": ("de", 134.73, 310.4),
    "it": ("it", 135.45, 302.82),
    "el": ("en", 130.65, 312.48),
    "ru": ("en", 130.65, 312.48),
    "ar": ("ar", 147.83, 332.55),
    "zh-Hans": ("zh", 142.73, 318.68),
    "ja": ("ja", 169.72, 391.1),
}

WIDE_FACES = {
    "Fraunces": "Noto Serif Display",
    "Lora": "Literata",
    "Geist": "Inter",
    "Bricolage Grotesque": "Commissioner",
    "Geist Mono": "JetBrains Mono",
}

HYPHEN_LOCALE = {
    "es": "es",
    "en": "en-us",
    "ca": "ca",
    "pt-BR": "pt",
    "fr": "fr",
    "de": "de",
    "it": "it",
    "el": "el",
    "ru": "ru",
}

PAGE_W = 210
PAGE_H = 280
M_TOP = 32.6
M_BOTTOM = 32.6
M_INNER = 20
M_OUTER = 20
TEXT_W = PAGE_W - M_INNER - M_OUTER
GUTTER = 7.5
OPENER_H = 110.5
COVER_ART_H = 166

mm = lambda v: {"value": v, "unit": "mm"}
pt = lambda v: {"value": v, "unit": "pt"}
em = lambda v: {"value": v, "unit": "em"}
at = lambda to, edge: {"to": to, "edge": edge}


def deep_replace_strings(obj: Any, mapping: dict[str, str]) -> Any:
    if isinstance(obj, str):
        return mapping.get(obj, obj)
    if isinstance(obj, list):
        return [deep_replace_strings(x, mapping) for x in obj]
    if isinstance(obj, dict):
        return {k: deep_replace_strings(v, mapping) for k, v in obj.items()}
    return obj


def _set_slot_text(slot_obj: dict, elem_id: str, new_content: str):
    for el in slot_obj.get("elements", []):
        if el.get("id") == elem_id:
            el["content"] = new_content


def build_latin_or_wide_config(base_es_cfg: dict, locale: str, loc_data: dict) -> dict:
    """Adapt the Spanish v2 config cleanly for Latin (en, ca, pt-BR, fr, de, it) or Wide (el, ru)."""
    cfg = copy.deepcopy(base_es_cfg)
    w = loc_data["wording"]

    cfg["locale"] = "en-us" if locale == "en" else locale
    cfg["bodyText"]["hyphenation"] = {"enabled": True, "locale": HYPHEN_LOCALE[locale]}

    # Opener kicker, part divider, running head, TOC part row
    _set_slot_text(cfg["headings"]["levels"][0]["advancedDesign"]["slot"], "openerKicker", w["kicker"])
    _set_slot_text(cfg["parts"]["design"], "partLabel", w["partLabel"])
    _set_slot_text(cfg["parts"]["design"], "partBook", w["book"])
    _set_slot_text(cfg["header"], "bookEven", w["book"])
    _set_slot_text(cfg["toc"]["parts"]["design"], "tocPart", w["tocPart"])

    # Heading style display names
    hs_names = loc_data.get("headingStyleNames", {})
    for hs in cfg["headingStyles"]:
        if hs["id"] in hs_names:
            hs["name"] = hs_names[hs["id"]]

    # Callout names & titles
    c_map = loc_data.get("callouts", {})
    for cs in cfg["calloutStyles"]:
        cid = cs["id"]
        if cid in c_map:
            if "name" in c_map[cid]:
                cs["name"] = c_map[cid]["name"]
            if "title" in c_map[cid] and "title" in cs:
                cs["title"] = c_map[cid]["title"]

    # Production versions
    prod = loc_data.get("production", {})
    for pv in cfg["production"]["versions"]:
        if pv["id"] in prod:
            pv["name"] = prod[pv["id"]]

    # Palette names
    pal = loc_data.get("paletteNames", {})
    for entry in cfg["colorPalette"]:
        if entry["id"] in pal:
            entry["name"] = pal[entry["id"]]

    # Resource types (Figure/Table/Video labels)
    rt_map = loc_data.get("resourceTypes", {})
    for rt in cfg["resourceTypes"]:
        if rt["id"] in rt_map:
            rt.update(rt_map[rt["id"]])

    # Allowed config strings check
    cfg["checks"] = {
        "contentInConfig": {
            "allow": [w["book"], "postext.dev · github.com/drnachio/postext"]
        }
    }

    # Wide-script font swap for Greek (el) and Russian (ru)
    if locale in ("el", "ru"):
        cfg = deep_replace_strings(cfg, WIDE_FACES)
        # Keep Fraunces for the Latin brand wordmark "Postext" on front/back cover
        for hs in cfg["headingStyles"]:
            if hs["id"] in ("cover", "back"):
                for el in hs.get("advancedDesign", {}).get("slot", {}).get("elements", []):
                    if el.get("id") in ("coverTitle", "backTitle"):
                        el["fontFamily"] = "Fraunces"
        cfg["comics"] = {
            "lettering": {"fontFamily": "Comic Relief"},
            "balloonStyles": [{"id": "sfx", "fontFamily": "Playpen Sans"}],
        }

    # Optional per-locale micro-geometry overrides (e.g. if a language needs 1mm margin tweak)
    geo = loc_data.get("geometryOverride", {})
    if "margins" in geo:
        cfg["page"]["margins"].update(geo["margins"])
    if "openerMinHeight" in geo:
        cfg["headings"]["levels"][0]["advancedDesign"]["minHeight"] = mm(geo["openerMinHeight"])

    return cfg


def build_arabic_config(base_es_cfg: dict, loc_data: dict) -> dict:
    """Authentic RTL right-bound Arabic edition with v2 flat aesthetic & unified bottom folios."""
    AR_TEXT = "Amiri"
    AR_HEAD = "Noto Kufi Arabic"
    AR_SANS = "IBM Plex Sans Arabic"
    BODY = 12.0
    LEAD = 20.0  # 7.0556 mm -> 30 lines = 211.67 mm; M_TOP=34, M_BOTTOM=34 -> 212.0 mm (30.05 lines!)

    cfg = copy.deepcopy(base_es_cfg)
    # Keep the original marker advance in the justified Arabic exercise headings.
    cfg["symbolFont"] = "Guide Levels Narrow"
    w = loc_data["wording"]

    def col_ref(cid: str):
        for p in cfg["colorPalette"]:
            if p["id"] == cid:
                return {"hex": p["value"]["hex"], "model": "hex", "paletteId": cid}
        return {"hex": "#15171c", "model": "hex"}

    # Replace fonts across the entire base config first
    cfg = deep_replace_strings(cfg, {
        "Fraunces": AR_HEAD,
        "Bricolage Grotesque": AR_HEAD,
        "Lora": AR_TEXT,
        "Geist": AR_SANS,
    })

    # Keep Fraunces for the Latin brand wordmark "Postext" on front cover
    for hs in cfg["headingStyles"]:
        if hs["id"] == "cover":
            for el in hs["advancedDesign"]["slot"]["elements"]:
                if el.get("id") == "coverTitle":
                    el["fontFamily"] = "Fraunces"

    # Strip letterSpacing, textTransform uppercase, and italic from all design text elements (breaks Arabic joins!)
    def clean_arabic_slot(slot_obj: dict):
        for el in slot_obj.get("elements", []):
            if el.get("kind") == "text":
                el["italic"] = False
                el.pop("letterSpacing", None)
                el.pop("textTransform", None)
                if el.get("id") == "openerNumber":
                    el["content"] = "{chapterNumber}"
                    el["fontSize"] = pt(108)
                if el.get("id") == "partNumber":
                    el["content"] = "{numberDecimal}"
                    el["fontSize"] = pt(132)

    cfg["locale"] = "ar"
    cfg["page"]["margins"] = {
        "top": mm(34.0), "bottom": mm(34.0), "left": mm(M_INNER), "right": mm(M_OUTER), "mirror": True
    }
    cfg["layout"] = {"layoutType": "double", "gutterWidth": mm(8.0)}
    cfg["bodyText"] = {
        **cfg["bodyText"],
        "fontFamily": AR_TEXT,
        "fontSize": pt(BODY),
        "lineHeight": pt(LEAD),
        "firstLineIndent": em(1.25),
        "hyphenation": {"enabled": False},
        "kashida": "auto",
        "kashidaPatterns": "naskh",
        "emphasis": "auto",
    }

    # Headings on exact 20pt baseline grid
    cfg["headings"]["fontFamily"] = AR_HEAD
    cfg["headings"]["levels"][0]["fontSize"] = pt(25)
    cfg["headings"]["levels"][0]["lineHeight"] = pt(34)
    cfg["headings"]["levels"][0]["dropCap"] = None
    cfg["headings"]["levels"][0].pop("dropCap", None)
    cfg["headings"]["levels"][0]["advancedDesign"]["minHeight"] = mm(112.0)
    _set_slot_text(cfg["headings"]["levels"][0]["advancedDesign"]["slot"], "openerKicker", w["kicker"])
    clean_arabic_slot(cfg["headings"]["levels"][0]["advancedDesign"]["slot"])

    cfg["headings"]["levels"][1].update({
        "fontFamily": AR_HEAD, "fontSize": pt(13.0), "lineHeight": pt(20.0),
        "marginTop": pt(20.0), "marginBottom": pt(10.0),
    })
    cfg["headings"]["levels"][2].update({
        "fontFamily": AR_HEAD, "fontSize": pt(10.8), "lineHeight": pt(20.0),
        "marginTop": pt(20.0), "marginBottom": pt(0.0),
    })
    cfg["headings"]["levels"][3].update({
        "fontFamily": AR_HEAD, "fontSize": pt(10.0), "lineHeight": pt(20.0),
        "marginTop": pt(12.0), "marginBottom": pt(0.0),
    })

    for hs in cfg["headingStyles"]:
        if "advancedDesign" in hs and "slot" in hs["advancedDesign"]:
            clean_arabic_slot(hs["advancedDesign"]["slot"])
        if hs["id"] in loc_data.get("headingStyleNames", {}):
            hs["name"] = loc_data["headingStyleNames"][hs["id"]]
    for ps in cfg.get("paragraphStyles", []):
        ps.pop("textTransform", None)
        ps.pop("letterSpacing", None)

    # Parts
    _set_slot_text(cfg["parts"]["design"], "partLabel", w["partLabel"])
    _set_slot_text(cfg["parts"]["design"], "partBook", w["book"])
    clean_arabic_slot(cfg["parts"]["design"])
    cfg["parts"]["bodyStyle"]["fontFamily"] = AR_TEXT
    cfg["parts"]["bodyStyle"]["fontSize"] = pt(12.0)
    cfg["parts"]["bodyStyle"]["lineHeight"] = pt(19.0)
    cfg["parts"]["bodyStyle"]["orderedLists"]["fontFamily"] = AR_SANS

    # Running heads (right-bound: even = right page, odd = left page) + unified bottom folios
    y = 34.0 - 13.0
    cfg["header"] = {
        "elements": [
            {
                "kind": "text", "id": "bookEven", "content": w["book"], "pages": "body", "parity": "even",
                "placement": {"anchor": at("page", "top-right"), "offset": {"x": mm(-M_OUTER), "y": mm(y)}, "size": {"width": mm(120), "height": "auto"}},
                "fontFamily": AR_SANS, "fontSize": pt(8.0), "fontWeight": 400, "italic": False,
                "color": col_ref("muted"), "align": "right", "verticalAlign": "top", "lineHeight": 1.2, "overflow": "ellipsis-end",
            },
            {
                "kind": "text", "id": "chapterOdd", "content": "{chapterTitle}", "pages": "body", "parity": "odd",
                "placement": {"anchor": at("page", "top-left"), "offset": {"x": mm(M_OUTER), "y": mm(y)}, "size": {"width": mm(130), "height": "auto"}},
                "fontFamily": AR_SANS, "fontSize": pt(8.0), "fontWeight": 400, "italic": False,
                "color": col_ref("muted"), "align": "left", "verticalAlign": "top", "lineHeight": 1.2, "overflow": "ellipsis-end",
            },
            {
                "kind": "rule", "id": "headRuleEven", "pages": "body", "parity": "even",
                "placement": {"anchor": at("page", "top-left"), "offset": {"x": mm(M_INNER), "y": mm(y + 6.0)}, "size": {"width": mm(TEXT_W), "height": pt(0.5)}},
                "color": col_ref("rule"), "thickness": pt(0.5),
            },
            {
                "kind": "rule", "id": "headRuleOdd", "pages": "body", "parity": "odd",
                "placement": {"anchor": at("page", "top-left"), "offset": {"x": mm(M_OUTER), "y": mm(y + 6.0)}, "size": {"width": mm(TEXT_W), "height": pt(0.5)}},
                "color": col_ref("rule"), "thickness": pt(0.5),
            },
        ]
    }
    clean_arabic_slot(cfg["footer"])

    # TOC
    _set_slot_text(cfg["toc"]["parts"]["design"], "tocPart", w["tocPart"])
    clean_arabic_slot(cfg["toc"]["parts"]["design"])
    cfg["toc"]["levels"][0]["fontSize"] = pt(11.0)
    cfg["toc"]["levels"][0]["lineHeight"] = pt(15.5)
    cfg["toc"]["unnumbered"]["italic"] = False
    cfg["toc"]["subtitle"]["italic"] = False
    cfg["toc"]["subtitle"]["fontSize"] = pt(8.6)

    # Callouts (flat solid fills, no tracking/uppercase/italic)
    c_map = loc_data.get("callouts", {})
    for cs in cfg["calloutStyles"]:
        if cs["id"] in c_map:
            if "name" in c_map[cs["id"]]:
                cs["name"] = c_map[cs["id"]]["name"]
            if "title" in c_map[cs["id"]] and "title" in cs:
                cs["title"] = c_map[cs["id"]]["title"]
        if "titleStyle" in cs:
            cs["titleStyle"].pop("textTransform", None)
            cs["titleStyle"]["letterSpacing"] = pt(0)
            cs["titleStyle"]["fontSize"] = pt(8.4)
        if "label" in cs:
            cs["label"].pop("textTransform", None)
            cs["label"]["letterSpacing"] = pt(0)
        if "body" in cs and cs["body"].get("fontFamily") == AR_SANS:
            cs["body"]["fontSize"] = pt(8.8)
            cs["body"]["lineHeight"] = pt(14.5)
        if cs["id"] == "quote":
            cs["icon"]["glyph"] = "«"
            cs["body"]["fontFamily"] = AR_TEXT
            cs["body"]["fontSize"] = pt(14.5)
            cs["body"]["lineHeight"] = pt(22)

    cfg["unorderedLists"] = {"bulletChar": "•", "color": col_ref("band"), "marginTop": pt(LEAD), "marginBottom": pt(LEAD)}
    cfg["orderedLists"] = {
        "color": col_ref("band"), "marginTop": pt(LEAD), "marginBottom": pt(LEAD),
        "levels": [
            {"level": 1, "numberFormat": "arabic", "separator": "-"},
            {"level": 2, "numberFormat": "abjad", "separator": "-"},
            {"level": 3, "numberFormat": "arabic", "prefix": "(", "separator": ")"},
        ],
    }
    cfg["captionStyle"]["labelSeparator"] = ": "
    cfg["captionStyle"]["fontSize"] = pt(8.0)
    cfg["tableStyle"]["bodyFontSize"] = pt(8.2)
    cfg["tableStyle"]["headerFontSize"] = pt(8.0)
    cfg["index"] = {
        "fontFamily": AR_SANS, "fontSize": pt(9.8), "lineHeight": pt(18.0),
        "entrySpacing": pt(4.0), "groups": {"marginTop": pt(16.0), "splitMinEntries": 1},
    }
    cfg["comics"] = {
        "lettering": {"fontFamily": "Playpen Sans Arabic"},
        "balloonStyles": [{"id": "sfx", "fontFamily": "Playpen Sans Arabic"}],
    }
    cfg["cover"]["elements"] = [
        {**e, "x": (PAGE_W - e["width"]) if e.get("zone") == "front" else e["x"]}
        for e in cfg["cover"]["elements"]
    ]
    for pv in cfg["production"]["versions"]:
        if pv["id"] in loc_data.get("production", {}):
            pv["name"] = loc_data["production"][pv["id"]]
    for entry in cfg["colorPalette"]:
        if entry["id"] in loc_data.get("paletteNames", {}):
            entry["name"] = loc_data["paletteNames"][entry["id"]]
    for rt in cfg["resourceTypes"]:
        if rt["id"] in loc_data.get("resourceTypes", {}):
            rt.update(loc_data["resourceTypes"][rt["id"]])
    for ps in cfg.get("paragraphStyles", []):
        ps.pop("textTransform", None)
        ps.pop("letterSpacing", None)
    for hs in cfg.get("headingStyles", []):
        if "advancedDesign" in hs and "slot" in hs["advancedDesign"]:
            for el in hs["advancedDesign"]["slot"].get("elements", []):
                el.pop("textTransform", None)
    cfg["checks"] = {"contentInConfig": {"allow": [w["book"], "postext.dev · github.com/drnachio/postext"]}}
    return cfg


def build_cjk_vertical_config(base_es_cfg: dict, locale: str, loc_data: dict) -> dict:
    """Authentic vertical-rl right-bound Chinese (zh-Hans) or Japanese (ja) v2 edition."""
    is_ja = locale == "ja"
    CJK_TEXT = "Noto Serif JP" if is_ja else "Noto Serif SC"
    CJK_SANS = "Noto Sans JP" if is_ja else "Noto Sans SC"
    BODY = 9.25 if is_ja else 9.5
    LEAD = 16.0
    TIER_CHARS = 34 if is_ja else 33
    V_M_TOP = 24.0
    V_M_BOTTOM = 24.0
    TEXT_H = PAGE_H - V_M_TOP - V_M_BOTTOM  # 232 mm
    V_GUTTER = round(TEXT_H - (2 * TIER_CHARS * BODY * 25.4) / 72.0, 2)
    OPENER_W = 68.0
    COVER_ART_W = 148.0

    cfg = copy.deepcopy(base_es_cfg)
    w = loc_data["wording"]

    def col_ref(cid: str):
        for p in cfg["colorPalette"]:
            if p["id"] == cid:
                return {"hex": p["value"]["hex"], "model": "hex", "paletteId": cid}
        return {"hex": "#15171c", "model": "hex"}

    def vtext(eid, content, anchor, *, offset=(0, 0), width=120, size=10, family=CJK_SANS, weight=400, color="ink", align="left", line_height=1.3, tracking=None, pages=None, parity=None, overflow=None, writing_mode=None):
        el = {
            "kind": "text", "id": eid, "content": content,
            "placement": {"anchor": anchor, "offset": {"x": mm(offset[0]), "y": mm(offset[1])}, "size": {"width": "auto" if width == "auto" else mm(width), "height": "auto"}},
            "fontFamily": family, "fontSize": pt(size), "fontWeight": weight, "italic": False,
            "color": col_ref(color), "align": align, "verticalAlign": "middle" if writing_mode else "top",
            "lineHeight": line_height,
        }
        if tracking:
            el["letterSpacing"] = pt(tracking)
        if pages:
            el["pages"] = pages
        if parity:
            el["parity"] = parity
        if overflow:
            el["overflow"] = overflow
        if writing_mode:
            el["writingMode"] = writing_mode
        return el

    def vbox(eid, cid, anchor, *, offset=(0, 0), width="fill", height="fill"):
        return {
            "kind": "box", "id": eid,
            "placement": {
                "anchor": anchor,
                "offset": {"x": mm(offset[0]), "y": mm(offset[1])},
                "size": {
                    "width": width if isinstance(width, (str, dict)) else mm(width),
                    "height": height if isinstance(height, (str, dict)) else mm(height),
                },
            },
            "style": {"backgroundColor": col_ref(cid) if cid else {"hex": "#00000000", "model": "hex"}, "borderRadius": mm(0)},
        }

    def vrule(eid, cid, anchor, *, offset=(0, 0), width=34, thickness=2):
        return {
            "kind": "rule", "id": eid,
            "placement": {"anchor": anchor, "offset": {"x": mm(offset[0]), "y": mm(offset[1])}, "size": {"width": mm(width), "height": pt(thickness)}},
            "color": col_ref(cid), "thickness": pt(thickness),
        }

    cfg = deep_replace_strings(cfg, {
        "Fraunces": CJK_SANS,
        "Bricolage Grotesque": CJK_SANS,
        "Lora": CJK_TEXT,
        "Geist": CJK_SANS,
    })

    cfg["locale"] = locale
    cfg["page"] = {
        "sizePreset": "21x28", "width": mm(PAGE_W), "height": mm(PAGE_H),
        "margins": {"top": mm(V_M_TOP), "bottom": mm(V_M_BOTTOM), "left": mm(M_INNER), "right": mm(M_OUTER), "mirror": True},
        "pageNumbering": {"format": "decimal" if is_ja else "cjk-decimal", "startAt": 1},
    }
    cfg["layout"] = {"layoutType": "double", "gutterWidth": mm(V_GUTTER), "writingMode": "vertical-rl"}
    cfg["bodyText"] = {
        **cfg["bodyText"],
        "fontFamily": CJK_TEXT, "fontSize": pt(BODY), "lineHeight": pt(LEAD),
        "firstLineIndent": em(1 if is_ja else 2), "indentAfterHeading": True, "paragraphSpacing": False,
        "hyphenation": {"enabled": False},
    }
    cfg["cjk"] = (
        {"latinSpacing": em(0.25), "uprightDigits": 2}
        if is_ja else
        {"region": "mainland", "lineBreak": "gb", "punctuationWidth": "kaiming", "compressAdjacent": True, "trimLineStart": True, "latinSpacing": em(0.25), "uprightDigits": 2}
    )

    # Vertical cover, back cover, front opener, chapter opener, part divider
    v_cover = {
        "enabled": True, "minHeight": mm(PAGE_W),
        "slot": {"elements": [
            vbox("coverBg", "night", at("bleed", "top-left")),
            {
                "kind": "image", "id": "coverArt", "resourceId": "guide-cover", "fit": "cover",
                "placement": {"anchor": at("bleed", "top-left"), "offset": {"x": mm(0), "y": mm(PAGE_W + 6 - COVER_ART_W)}, "size": {"width": mm(PAGE_H + 6), "height": mm(COVER_ART_W)}},
            },
            vtext("coverKicker", "{attr.kicker}", at("page", "top-left"), offset=(40, 12), width=110, size=9, family=CJK_SANS, weight=700, color="gilt", tracking=1),
            vtext("coverTitle", "{title}", at("#coverKicker", "below"), offset=(0, 2), width=200, size=76, family="Fraunces", weight=700, color="white", line_height=1.0),
            vrule("coverRule", "gilt", at("#coverTitle", "below"), offset=(0, 3), width=34, thickness=2),
            vtext("coverSubtitle", "{subtitle}", at("#coverRule", "below"), offset=(0, 3), width=150, size=14.5, family=CJK_TEXT, color="white", line_height=1.35, tracking=1.5),
            vtext("coverPublisher", "{attr.publisher}", at("page", "top-left"), offset=(162, 12), width=PAGE_H - 162 - V_M_BOTTOM, size=7.5, family=CJK_SANS, color="mist", line_height=1.6),
        ]},
    }
    v_back_bands = [
        vbox(f"backBand{k}", cid, at("page", "top-left"), offset=(40 + k * 14, 12), width=12, height=2.5)
        for k, cid in enumerate(["main-color", "gilt", "teal", "vermilion", "indigo"])
    ]
    v_back = {
        "enabled": True, "minHeight": mm(PAGE_W),
        "slot": {"elements": [
            vbox("backBg", "night", at("bleed", "top-left")),
            *v_back_bands,
            vtext("backTitle", "{attr.book}", at("page", "top-left"), offset=(40, 20), width=200, size=58, family="Fraunces", weight=700, color="white", line_height=1.0),
            vrule("backRule", "gilt", at("#backTitle", "below"), offset=(0, 3), width=34, thickness=2),
            vtext("backBlurb", "{attr.blurb}", at("#backRule", "below"), offset=(0, 4), width=150, size=12.5, family=CJK_TEXT, color="white", line_height=1.7, tracking=1),
            vtext("backSite", "{attr.licence}", at("page", "top-left"), offset=(200, 12), width=PAGE_H - 200 - V_M_BOTTOM, size=7.5, family=CJK_SANS, color="mist", line_height=1.6),
        ]},
    }
    v_front = {
        "enabled": True, "minHeight": mm(24),
        "slot": {"elements": [
            vbox("frontStripe", "band", at("bleed", "top-left"), height=5),
            vbox("frontGilt", "gilt", at("#frontStripe", "below"), width={"to": "bleed", "edge": "right"}, height=0.6),
            vtext("frontTitle", "{titleText}", at("container", "top-left"), offset=(0, 0), width=90, size=28, family=CJK_SANS, weight=700, line_height=1.2, tracking=6),
            vrule("frontRule", "band", at("#frontTitle", "below"), offset=(0, 4), width=34, thickness=2),
        ]},
    }
    v_opener = {
        "enabled": True, "minHeight": mm(OPENER_W + 6),
        "slot": {"elements": [
            vbox("openerLeadPad", None, at("#openerLead", "below"), width=0, height=12),
            {
                "kind": "box", "id": "openerBand",
                "placement": {
                    "anchor": at("bleed", "top-left"), "offset": {"x": mm(0), "y": mm(0)},
                    "size": {"width": "fill", "height": {"to": "#openerLeadPad", "edge": "bottom"}, "minHeight": mm(3 + M_OUTER + OPENER_W)},
                },
                "style": {"backgroundColor": col_ref("band"), "borderRadius": mm(0)},
            },
            vbox("openerFoot", "ink", at("#openerBand", "below"), width={"to": "bleed", "edge": "right"}, height=1.6),
            vbox("openerGilt", "gilt", at("#openerFoot", "below"), width={"to": "bleed", "edge": "right"}, height=0.6),
            vtext("openerNumber", "{numberDecimal}", at("container", "top-right"), offset=(0, -2), width=52, size=100, family="Fraunces", weight=800, color="white", align="right", line_height=1.0),
            vtext("openerKicker", w["kicker"], at("container", "top-left"), offset=(0, 2), width=124, size=9, family=CJK_SANS, weight=700, color="white", tracking=1, overflow="ellipsis-end"),
            vrule("openerRule", "white", at("#openerKicker", "below"), offset=(0, 3), width=22, thickness=1.5),
            vtext("openerTitle", "{titleText}", at("#openerRule", "below"), offset=(0, 4), width=150, size=25, family=CJK_SANS, weight=700, color="white", line_height=1.25),
            vtext("openerLead", "{attr.lead}", at("#openerTitle", "below"), offset=(0, 4), width=150, size=9.8, family=CJK_TEXT, color="white", line_height=1.72),
        ]},
    }

    # Headings
    cfg["headings"]["fontFamily"] = CJK_SANS
    cfg["headings"]["keepWithNextSpread"] = is_ja
    cfg["headings"]["levels"][0].update({
        "fontSize": pt(26), "lineHeight": pt(32), "numberingTemplate": "第{1:一}章",
        "numberSeparator": "　", "advancedDesign": v_opener,
        "breakBefore": {"enabled": True, "parity": "always-odd"},
    })
    cfg["headings"]["levels"][0].pop("dropCap", None)
    if is_ja:
        cfg["headings"]["levels"][1] = {"level": 2, "fontFamily": CJK_SANS, "fontSize": pt(12), "lineHeight": pt(16), "fontWeight": 700, "color": col_ref("band"), "numberingTemplate": "", "lineSpan": 3, "indent": em(3)}
        cfg["headings"]["levels"][2] = {"level": 3, "fontFamily": CJK_SANS, "fontSize": pt(10.5), "lineHeight": pt(16), "fontWeight": 700, "color": col_ref("band"), "numberingTemplate": "", "lineSpan": 2, "indent": em(4)}
        cfg["headings"]["levels"][3] = {"level": 4, "fontFamily": CJK_SANS, "fontSize": pt(BODY), "lineHeight": pt(16), "fontWeight": 700, "color": col_ref("band"), "numberingTemplate": "", "lineSpan": 1, "indent": em(5)}
    else:
        cfg["headings"]["levels"][1].update({"fontFamily": CJK_SANS, "fontSize": pt(12.5), "lineHeight": pt(16), "marginTop": pt(16), "marginBottom": pt(8)})
        cfg["headings"]["levels"][2].update({"fontFamily": CJK_SANS, "fontSize": pt(10.5), "lineHeight": pt(16), "marginTop": pt(16), "marginBottom": pt(0)})
        cfg["headings"]["levels"][3].update({"fontFamily": CJK_SANS, "fontSize": pt(9.5), "lineHeight": pt(16), "marginTop": pt(10), "marginBottom": pt(0)})

    # Heading styles
    hs_names = loc_data.get("headingStyleNames", {})
    for hs in cfg["headingStyles"]:
        if hs["id"] in hs_names:
            hs["name"] = hs_names[hs["id"]]
        if hs["id"] == "cover":
            hs["advancedDesign"] = v_cover
            hs.pop("margins", None)
        elif hs["id"] == "back":
            hs["advancedDesign"] = v_back
        elif hs["id"] in ("contents", "front-double", "index", "glossary"):
            hs["advancedDesign"] = v_front
            if hs["id"] in ("contents", "front-double"):
                hs["margins"] = {"top": mm(20), "bottom": mm(20), "left": mm(M_INNER), "right": mm(M_OUTER)}
            if hs["id"] in ("front-double", "index", "glossary"):
                hs["layout"] = {"layoutType": "double", "gutterWidth": mm(V_GUTTER)}

    # Parts
    cfg["parts"] = {
        "breakBefore": {"parity": "always-odd"},
        "breakAfter": {"enabled": True, "parity": "any"},
        "margins": {"top": mm(46), "bottom": mm(40), "left": mm(86), "right": mm(66)},
        "design": {"elements": [
            vbox("partBg", "band", at("bleed", "top-left")),
            vbox("partNight", "ink", at("bleed", "bottom-left"), height=56),
            vbox("partGiltLine", "gilt", at("#partNight", "above"), width={"to": "bleed", "edge": "right"}, height=0.8),
            vtext("partLabel", w["partLabel"], at("page", "top-left"), offset=(46, M_OUTER), width=64, size=13, family=CJK_SANS, weight=700, color="white", tracking=4),
            vrule("partRule", "white", at("#partLabel", "below"), offset=(0, 5), width=34, thickness=2),
            vtext("partTitle", "{titleText}", at("#partRule", "below"), offset=(0, 6), width=160, size=60, family=CJK_SANS, weight=700, color="white", line_height=1.1, tracking=8),
            vtext("partBook", w["book"], at("page", "bottom-left"), offset=(46, -24), width=100, size=8, family=CJK_SANS, weight=700, color="mist", tracking=1),
        ]},
        "bodyStyle": {
            "fontFamily": CJK_TEXT, "fontSize": pt(11), "lineHeight": pt(18), "color": col_ref("white"), "textAlign": "left",
            "numberColor": col_ref("white"), "bulletColor": col_ref("white"),
            "orderedLists": {
                "numberFormat": "japanese-informal" if is_ja else "simp-chinese-informal",
                "prefix": "第", "separator": "章", "gap": mm(3), "indent": mm(0),
                "fontFamily": CJK_SANS, "numberFontSize": pt(9), "itemSpacing": pt(2),
            },
        },
    }

    # Vertical TOC
    cfg["toc"] = {
        "levels": [{
            "level": 1, "fontFamily": CJK_SANS, "fontSize": pt(10.5), "lineHeight": pt(14.5), "fontWeight": 600, "color": col_ref("ink"),
            "numberWidth": mm(12), "numberGap": mm(2), "numberFontFamily": CJK_SANS, "numberFontSize": pt(8.5), "numberColor": col_ref("band"), "marginTop": pt(2.5),
        }],
        "unnumbered": {"fontFamily": CJK_TEXT, "fontWeight": 400, "italic": False, "color": col_ref("ink")},
        "pageNumber": {"fontFamily": CJK_SANS, "fontSize": pt(8.5), "fontWeight": 700, "color": col_ref("ink"), "width": mm(11)},
        "leader": {"enabled": True, "char": "·", "gap": mm(1.5)},
        "groups": {"keepTogether": True},
        "subtitle": {"enabled": True, "attr": "summary", "fontFamily": CJK_TEXT, "fontSize": pt(7.2), "italic": False, "color": col_ref("muted"), "indent": mm(14)},
        "parts": {
            "enabled": True, "height": pt(15), "marginTop": pt(8), "marginBottom": pt(1.5),
            "design": {"elements": [
                vbox("tocPartBand", "band", at("container", "left"), width=6.5, height=6.5),
                vtext("tocPart", w["tocPart"], at("#tocPartBand", "right-of"), offset=(2.8, 0), width=150, size=8.5, family=CJK_SANS, weight=700, color="band", tracking=1),
            ]},
        },
    }

    # Running heads + unified folios on all content pages (clean blanks!)
    if is_ja:
        body_em = (BODY * 25.4) / 72.0
        def ja_edge(eid, content, parity, foot, size, color, weight, pages, inset):
            right = parity == "even"
            y = -(V_M_BOTTOM - body_em - size * 0.42) if foot else (V_M_TOP - body_em - size * 0.42)
            return {
                "kind": "text", "id": eid, "content": content, "pages": pages, "parity": parity,
                "placement": {
                    "anchor": at("page", f"{'bottom' if foot else 'top'}-{'right' if right else 'left'}"),
                    "offset": {"x": mm(-(M_OUTER + inset) if right else (M_OUTER + inset)), "y": mm(y)},
                    "size": {"width": mm(120), "height": "auto"},
                },
                "fontFamily": CJK_SANS, "fontSize": pt(size), "fontWeight": weight, "italic": False,
                "color": col_ref(color), "align": "right" if right else "left", "verticalAlign": "top",
                "lineHeight": 1.2, "overflow": "ellipsis-end",
            }
        cfg["header"] = {"elements": [
            ja_edge("headEven", w["book"], "even", False, 7.5, "muted", 400, "body", body_em),
            ja_edge("headOdd", "{chapterNumber}　{chapterTitle}", "odd", False, 7.5, "muted", 400, "body", body_em),
        ]}
        cfg["footer"] = {"elements": [
            ja_edge("folioEven", "{pageNumber}", "even", True, 8.5, "band", 700, "body", 0),
            ja_edge("folioOdd", "{pageNumber}", "odd", True, 8.5, "band", 700, "body", 0),
            ja_edge("folioOpenerEven", "{pageNumber}", "even", True, 8.5, "band", 700, "opener", 0),
            ja_edge("folioOpenerOdd", "{pageNumber}", "odd", True, 8.5, "band", 700, "opener", 0),
        ]}
    else:
        def zh_edge(eid, content, edge, size, color, weight, pages, parity=None):
            el = {
                "kind": "text", "id": eid, "content": content, "writingMode": "vertical-rl", "pages": pages,
                "placement": {"anchor": at("outer", edge), "offset": {"x": mm(0), "y": em(4 if edge == "top" else -5)}, "size": {"width": "auto", "height": "auto"}},
                "fontFamily": CJK_SANS, "fontSize": pt(size), "fontWeight": weight, "italic": False,
                "color": col_ref(color), "align": "left", "verticalAlign": "middle", "lineHeight": 1.2, "overflow": "clip", "letterSpacing": pt(1),
            }
            if parity:
                el["parity"] = parity
            return el
        cfg["header"] = {"elements": [
            zh_edge("headEven", w["book"], "top", 7.6, "muted", 400, "body", "even"),
            zh_edge("headOdd", "{chapterNumber}　{chapterTitle}", "top", 7.6, "muted", 400, "body", "odd"),
            zh_edge("folioBody", "{pageNumber}", "bottom", 8.5, "band", 700, "body"),
            zh_edge("folioOpener", "{pageNumber}", "bottom", 8.5, "band", 700, "opener"),
        ]}
        cfg["footer"] = {"elements": []}

    # Callouts: pure flat tonal fills (NO stripes!), vertical corner bracket quote
    c_map = loc_data.get("callouts", {})
    for cs in cfg["calloutStyles"]:
        if cs["id"] in c_map:
            if "name" in c_map[cs["id"]]:
                cs["name"] = c_map[cs["id"]]["name"]
            if "title" in c_map[cs["id"]] and "title" in cs:
                cs["title"] = c_map[cs["id"]]["title"]
        if "titleStyle" in cs:
            cs["titleStyle"].pop("textTransform", None)
            cs["titleStyle"]["letterSpacing"] = pt(0)
        if "label" in cs:
            cs["label"].pop("textTransform", None)
            cs["label"]["letterSpacing"] = pt(0)
        if "body" in cs and cs["body"].get("fontFamily") == CJK_SANS:
            cs["body"]["lineHeight"] = pt(13.5)
            cs["body"]["textAlign"] = "justify" if is_ja else "left"
        if cs["id"] == "quote":
            cs["icon"] = {"kind": "glyph", "glyph": "﹃", "fontFamily": CJK_TEXT, "fontWeight": 700, "size": mm(12), "color": col_ref("band"), "align": "top", "position": "inline"}
            cs["padding"] = {"top": mm(1), "right": mm(0), "bottom": mm(2.4), "left": mm(0)}
            cs["body"].update({"fontFamily": CJK_TEXT, "fontSize": pt(13), "lineHeight": pt(20), "fontWeight": 700, "boldFontWeight": 700})

    cfg["links"] = {"print": "notes", "show": "url", "urlDisplay": "short", "repeat": "first", "style": {"color": col_ref("band"), "underline": "solid"}}
    cfg["captionStyle"].update({"labelNumberGap": "", "labelSeparator": "　", "fontSize": pt(7.6)})
    cfg["unorderedLists"] = {"bulletChar": "・" if is_ja else "•", "color": col_ref("band")}
    cfg["orderedLists"] = {"color": col_ref("band")}
    cfg["index"] = {"fontFamily": CJK_SANS, "fontSize": pt(9.2), "lineHeight": pt(16.0), "entrySpacing": pt(3.0), "groups": {"marginTop": pt(14.0), "splitMinEntries": 1}}
    cfg["pageTemplates"][0]["frames"][2]["minHeight"] = mm(52)

    for pv in cfg["production"]["versions"]:
        if pv["id"] in loc_data.get("production", {}):
            pv["name"] = loc_data["production"][pv["id"]]
    for entry in cfg["colorPalette"]:
        if entry["id"] in loc_data.get("paletteNames", {}):
            entry["name"] = loc_data["paletteNames"][entry["id"]]
    for rt in cfg["resourceTypes"]:
        if rt["id"] in loc_data.get("resourceTypes", {}):
            rt.update(loc_data["resourceTypes"][rt["id"]])
    for ps in cfg.get("paragraphStyles", []):
        ps.pop("textTransform", None)
        ps.pop("letterSpacing", None)
    for hs in cfg.get("headingStyles", []):
        if "advancedDesign" in hs and "slot" in hs["advancedDesign"]:
            for el in hs["advancedDesign"]["slot"].get("elements", []):
                el.pop("textTransform", None)
    cfg["checks"] = {"contentInConfig": {"allow": [w["book"], "postext.dev · github.com/drnachio/postext"]}}
    return cfg


def build_locale_config(base_es_cfg: dict, locale: str, loc_data: dict) -> dict:
    if locale == "ar":
        return build_arabic_config(base_es_cfg, loc_data)
    if locale in ("zh-Hans", "ja"):
        return build_cjk_vertical_config(base_es_cfg, locale, loc_data)
    return build_latin_or_wide_config(base_es_cfg, locale, loc_data)


def build_locale_resource_overrides(base_resources: list[dict], locale: str, loc_data: dict, svg_ids_present: set[str]) -> list[dict]:
    """Build localized.<locale>.resources override list (or full standalone resources)."""
    caps = loc_data.get("captions", {})
    tables = loc_data.get("tables", {})
    cut, dur_showreel, dur_tut = VIDEO_CUTS.get(locale, ("en", 130.65, 312.48))
    overrides = []
    for r in base_resources:
        rid = r["id"]
        ov: dict[str, Any] = {"id": rid}
        changed = False
        if r["kind"] == "svg" and rid in svg_ids_present:
            ov["file"] = f"resources/{locale}/{rid}.svg"
            changed = True
        if locale in ("zh-Hans", "ja") and rid != "guide-cover" and r.get("placement", {}).get("span") == "page":
            # In vertical-rl two-tier layout, span="column" occupies the top tier so vertical
            # prose flows cleanly across the bottom tier instead of leaving 65% of the page blank.
            ov["placement"] = {"position": "top", "span": "column"}
            changed = True
        if rid in caps:
            if "caption" in caps[rid]:
                ov["caption"] = caps[rid]["caption"]
                changed = True
            if "altText" in caps[rid]:
                ov["altText"] = caps[rid]["altText"]
                changed = True
        if r["kind"] == "video":
            path_slug = "showreel" if rid == "postext-showreel" else "tutorial"
            dur = dur_showreel if rid == "postext-showreel" else dur_tut
            vid = copy.deepcopy(r["video"])
            vid["url"] = f"https://postext-media.a2r-crew.workers.dev/{path_slug}/v1/{cut}/master.m3u8"
            vid["duration"] = dur
            ov["video"] = vid
            changed = True
        if r["kind"] == "table" and rid in tables:
            td = tables[rid]
            ov["caption"] = td["caption"]
            base_model = r["table"]["model"]
            aligns = [cell.get("align", "left") for cell in base_model["rows"][0]]
            model_rows = [[{"content": h, "isHeader": True, "align": aligns[i]} for i, h in enumerate(td["headers"])]]
            for row in td["rows"]:
                model_rows.append([{"content": c, "align": aligns[i]} for i, c in enumerate(row)])
            ov["table"] = {"model": {"headerRowCount": 1, "columnWidths": base_model["columnWidths"], "rows": model_rows}}
            changed = True
        if changed:
            overrides.append(ov)
    return overrides
