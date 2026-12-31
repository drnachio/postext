#!/usr/bin/env python3
"""Generate preset.json for the alternative Spanish Postext Guide (v2).

Follows the postext-port skill contract:
- All design measurements and tokens are defined here as constants.
- Zero book prose in config (content stays strictly in chapters/es/*.md and resource captions).
- Always regenerate preset.json by running this script; never hand-edit preset.json.
"""

from __future__ import annotations

import argparse
import copy
import json
import re
from pathlib import Path

from multilingual_configs import (
    build_locale_config,
    build_locale_resource_overrides,
)

ROOT = Path(__file__).resolve().parent
CHAPTERS_ROOT = ROOT / "chapters"
CHAPTERS_DIR = CHAPTERS_ROOT / "es"
FONTS_DIR = ROOT / "fonts"
RESOURCES_DIR = ROOT / "resources"
I18N_DIR = ROOT / "i18n"

LOCALE_ORDER = ["es", "ca", "en", "ar", "zh-Hans", "ja", "pt-BR", "fr", "de", "it", "el", "ru"]

# ---------------------------------------------------------------------------
# Page geometry & typographic constants (Postext corporate identity)
# ---------------------------------------------------------------------------
PAGE_W = 210
PAGE_H = 280
M_TOP = 32.6
M_BOTTOM = 32.6
M_INNER = 20
M_OUTER = 20
TEXT_W = PAGE_W - M_INNER - M_OUTER  # 170 mm
GUTTER = 7.5  # Two columns of 81.25 mm each
OPENER_H = 110.5
COVER_ART_H = 166

DISPLAY = "Fraunces"
TEXT = "Lora"
SANS = "Geist"
HEAD = "Bricolage Grotesque"
CODE = "Geist Mono"

COLOURS = {
    "ink": "#15171c",
    "night": "#0e1014",
    "paper": "#ffffff",
    "white": "#ffffff",
    "band": "#8f6408",
    "gilt": "#d8a21b",
    "main-color": "#2b4acb",
    "vermilion": "#c0452f",
    "teal": "#1f7a6d",
    "indigo": "#4a3b7c",
    "muted": "#5a5f6b",
    "mist": "#b9bcc4",
    "rule": "#dad5cb",
    "tint": "#faf4e4",
    "panel": "#f3f5fa",
}

PALETTE_NAMES_ES = {
    "ink": "Tinta",
    "night": "Noche de cubierta",
    "paper": "Papel",
    "white": "Blanco",
    "band": "Color de parte",
    "gilt": "Oro metálico",
    "main-color": "Azul Postext",
    "vermilion": "Bermellón",
    "teal": "Verde azulado",
    "indigo": "Índigo editorial",
    "muted": "Gris de notas",
    "mist": "Bruma",
    "rule": "Filetes",
    "tint": "Fondo cálido",
    "panel": "Fondo frío",
}

# ---------------------------------------------------------------------------
# Small builders
# ---------------------------------------------------------------------------
mm = lambda v: {"value": v, "unit": "mm"}
pt = lambda v: {"value": v, "unit": "pt"}
em = lambda v: {"value": v, "unit": "em"}
col = lambda cid: {"hex": COLOURS[cid], "model": "hex", "paletteId": cid}
at = lambda to, edge: {"to": to, "edge": edge}


def placement(anchor, offset=(0, 0), size=None):
    out = {"anchor": anchor, "offset": {"x": mm(offset[0]), "y": mm(offset[1])}}
    if size is not None:
        out["size"] = size
    return out


def text_el(
    eid,
    content,
    anchor,
    *,
    offset=(0, 0),
    width=None,
    size=10,
    family=SANS,
    weight=400,
    italic=False,
    color="ink",
    align="left",
    line_height=1.2,
    tracking=None,
    upper=False,
    overflow="wrap",
    hyphenate=False,
    parity=None,
    pages=None,
):
    el = {
        "kind": "text",
        "id": eid,
        "placement": placement(anchor, offset, {"width": mm(width) if width is not None else "auto", "height": "auto"}),
        "content": content,
        "fontFamily": family,
        "fontSize": pt(size),
        "fontWeight": weight,
        "italic": italic,
        "color": col(color),
        "align": align,
        "verticalAlign": "middle",
        "lineHeight": line_height,
        "overflow": overflow,
    }
    if tracking:
        el["letterSpacing"] = pt(tracking)
    if upper:
        el["textTransform"] = "uppercase"
    if hyphenate:
        el["hyphenate"] = True
    if parity:
        el["parity"] = parity
    if pages:
        el["pages"] = pages
    return el


def box_el(eid, fill, anchor, *, offset=(0, 0), width=None, height=None, parity=None, pages=None):
    el = {
        "kind": "box",
        "id": eid,
        "placement": placement(
            anchor,
            offset,
            {
                "width": mm(width) if isinstance(width, (int, float)) else (width or "fill"),
                "height": mm(height) if isinstance(height, (int, float)) else (height or "fill"),
            },
        ),
        "style": {"backgroundColor": col(fill), "borderRadius": mm(0)} if fill else {},
    }
    if parity:
        el["parity"] = parity
    if pages:
        el["pages"] = pages
    return el


def rule_el(eid, color, anchor, *, offset=(0, 0), width=30, thickness=1, parity=None, pages=None):
    el = {
        "kind": "rule",
        "id": eid,
        "direction": "horizontal",
        "placement": placement(anchor, offset, {"width": mm(width)}),
        "color": col(color),
        "thickness": pt(thickness),
    }
    if parity:
        el["parity"] = parity
    if pages:
        el["pages"] = pages
    return el


def image_el(eid, resource_id, anchor, *, offset=(0, 0), width=100, height=100):
    return {
        "kind": "image",
        "id": eid,
        "placement": placement(anchor, offset, {"width": mm(width), "height": mm(height)}),
        "resourceId": resource_id,
    }


def slot(*elements):
    return {"elements": list(elements)}


# ---------------------------------------------------------------------------
# Design slots: cover, back cover, front/contents opener, chapter opener, part, heads
# ---------------------------------------------------------------------------
def cover_design():
    return {
        "enabled": True,
        "minHeight": mm(PAGE_H),
        "slot": slot(
            box_el("coverBg", "night", at("bleed", "top-left")),
            image_el("coverArt", "guide-cover", at("bleed", "top-left"), width=PAGE_W + 6, height=COVER_ART_H),
            box_el("coverAccent", "gilt", at("bleed", "top-left"), offset=(0, COVER_ART_H), height=0.8),
            text_el(
                "coverKicker",
                "{attr.kicker}",
                at("page", "top-left"),
                offset=(M_OUTER, COVER_ART_H + 3.5),
                width=TEXT_W,
                size=8.8,
                weight=600,
                color="gilt",
                upper=True,
                tracking=2.4,
            ),
            text_el(
                "coverTitle",
                "{title}",
                at("#coverKicker", "below"),
                offset=(0, 2.5),
                width=TEXT_W,
                size=84,
                family=DISPLAY,
                weight=700,
                color="white",
                line_height=0.94,
            ),
            rule_el("coverRule", "gilt", at("#coverTitle", "below"), offset=(0, 5), width=38, thickness=2),
            text_el(
                "coverSubtitle",
                "{subtitle}",
                at("#coverRule", "below"),
                offset=(0, 5),
                width=148,
                size=16,
                family=TEXT,
                italic=True,
                color="white",
                line_height=1.28,
            ),
            text_el(
                "coverPublisher",
                "{attr.publisher}",
                at("page", "bottom-left"),
                offset=(M_OUTER, -13),
                width=TEXT_W,
                size=7.4,
                color="mist",
                upper=True,
                tracking=1.5,
            ),
        ),
    }


def back_cover_design():
    y = 60
    bands = [
        box_el(f"backBand{k}", cid, at("page", "top-left"), offset=(M_OUTER + k * 14, y), width=12, height=2.6)
        for k, cid in enumerate(["main-color", "gilt", "teal", "vermilion", "indigo"])
    ]
    return {
        "enabled": True,
        "minHeight": mm(PAGE_H),
        "slot": slot(
            box_el("backBg", "night", at("bleed", "top-left")),
            *bands,
            text_el(
                "backTitle",
                "{attr.book}",
                at("page", "top-left"),
                offset=(M_OUTER, y + 12),
                width=TEXT_W,
                size=46,
                family=DISPLAY,
                weight=700,
                color="white",
                line_height=1.0,
            ),
            text_el(
                "backBlurb",
                "{attr.blurb}",
                at("#backTitle", "below"),
                offset=(0, 9),
                width=136,
                size=13.5,
                family=TEXT,
                italic=True,
                color="white",
                line_height=1.45,
            ),
            rule_el("backRule", "gilt", at("#backBlurb", "below"), offset=(0, 10), width=36, thickness=2),
            text_el(
                "backSite",
                "postext.dev · github.com/drnachio/postext",
                at("page", "bottom-left"),
                offset=(M_OUTER, -22),
                width=TEXT_W,
                size=9,
                weight=600,
                color="gilt",
                upper=True,
                tracking=1.6,
            ),
            text_el(
                "backLicence",
                "{attr.licence}",
                at("page", "bottom-left"),
                offset=(M_OUTER, -13),
                width=TEXT_W,
                size=7.5,
                color="mist",
                upper=True,
                tracking=1.5,
            ),
        ),
    }


def front_opener():
    return {
        "enabled": True,
        "minHeight": mm(28),
        "slot": slot(
            box_el("frontStripe", "band", at("bleed", "top-left"), height=5),
            box_el("frontGilt", "gilt", at("#frontStripe", "below"), width={"to": "bleed", "edge": "right"}, height=0.6),
            text_el(
                "frontTitle",
                "{titleText}",
                at("container", "top-left"),
                offset=(0, 2),
                width=TEXT_W,
                size=34,
                family=DISPLAY,
                weight=700,
                line_height=1.05,
            ),
            rule_el("frontRule", "band", at("#frontTitle", "below"), offset=(0, 4.5), width=36, thickness=2),
        ),
    }


def chapter_opener():
    band_min = 3 + M_TOP + OPENER_H
    return {
        "enabled": True,
        "minHeight": mm(OPENER_H + 5),
        "slot": slot(
            box_el("openerLeadPad", None, at("#openerLead", "below"), width=0, height=11),
            {
                "kind": "box",
                "id": "openerBand",
                "placement": {
                    "anchor": at("bleed", "top-left"),
                    "offset": {"x": mm(0), "y": mm(0)},
                    "size": {"width": "fill", "height": {"to": "#openerLeadPad", "edge": "bottom"}, "minHeight": mm(band_min)},
                },
                "style": {"backgroundColor": col("band"), "borderRadius": mm(0)},
            },
            box_el("openerFoot", "ink", at("#openerBand", "below"), width={"to": "bleed", "edge": "right"}, height=1.6),
            box_el("openerGilt", "gilt", at("#openerFoot", "below"), width={"to": "bleed", "edge": "right"}, height=0.6),
            box_el("openerFootPad", None, at("#openerGilt", "below"), width=0, height=1.5),
            text_el(
                "openerNumber",
                "{chapterNumber}",
                at("container", "top-right"),
                offset=(0, 2),
                width=60,
                size=124,
                family=DISPLAY,
                weight=800,
                color="white",
                align="right",
                line_height=1.0,
            ),
            text_el(
                "openerKicker",
                "Capítulo {chapterNumber} · {partTitle}",
                at("container", "top-left"),
                offset=(0, 12),
                width=114,
                size=8.4,
                weight=600,
                color="white",
                upper=True,
                tracking=2.2,
                overflow="ellipsis-end",
            ),
            rule_el("openerRule", "white", at("#openerKicker", "below"), offset=(0, 4.0), width=26, thickness=1.5),
            text_el(
                "openerTitle",
                "{titleText}",
                at("#openerRule", "below"),
                offset=(0, 5.5),
                width=110,
                size=32,
                family=DISPLAY,
                weight=700,
                color="white",
                line_height=1.04,
            ),
            text_el(
                "openerLead",
                "{attr.lead}",
                at("#openerTitle", "below"),
                offset=(0, 6.0),
                width=TEXT_W - 14,
                size=10.6,
                family=TEXT,
                italic=True,
                color="white",
                line_height=1.42,
                hyphenate=True,
            ),
        ),
    }


def part_design():
    return slot(
        box_el("partBg", "band", at("bleed", "top-left")),
        box_el("partNight", "ink", at("bleed", "bottom-left"), height=56),
        box_el("partGiltLine", "gilt", at("#partNight", "above"), width={"to": "bleed", "edge": "right"}, height=0.8),
        text_el("partLabel", "Parte", at("page", "top-left"), offset=(M_OUTER, 42), width=TEXT_W, size=10, weight=600, color="white", upper=True, tracking=3.2),
        text_el("partNumber", "{number}", at("#partLabel", "below"), offset=(0, 1), width=TEXT_W, size=146, family=DISPLAY, weight=800, color="white", line_height=1.0),
        rule_el("partRule", "white", at("#partNumber", "below"), offset=(0, 4), width=36, thickness=2),
        text_el("partTitle", "{titleText}", at("#partRule", "below"), offset=(0, 6), width=TEXT_W, size=40, family=DISPLAY, weight=700, color="white", line_height=1.04),
        text_el("partBook", "Guía de Postext", at("page", "bottom-left"), offset=(M_OUTER, -22), width=TEXT_W, size=8, weight=600, color="mist", upper=True, tracking=2.0),
    )


def running_heads():
    y = M_TOP - 13
    common = {"pages": "body", "size": 7.4, "color": "muted", "upper": True, "tracking": 1.4, "overflow": "ellipsis-end"}
    return slot(
        text_el("bookEven", "Guía de Postext", at("page", "top-left"), offset=(M_OUTER, y), width=120, parity="even", **common),
        text_el("chapterOdd", "{chapterTitle}", at("page", "top-right"), offset=(-M_OUTER, y), width=130, parity="odd", align="right", **common),
        rule_el("headRuleEven", "rule", at("page", "top-left"), offset=(M_OUTER, y + 5.5), width=TEXT_W, thickness=0.5, parity="even", pages="body"),
        rule_el("headRuleOdd", "rule", at("page", "top-left"), offset=(M_INNER, y + 5.5), width=TEXT_W, thickness=0.5, parity="odd", pages="body"),
    )


def opener_footer():
    y_foot = -11
    return slot(
        text_el("folioOpener", "{pageNumber}", at("page", "bottom"), offset=(0, y_foot), width=30, pages="opener", size=8.5, weight=700, color="band", align="center"),
        text_el("folioBody", "{pageNumber}", at("page", "bottom"), offset=(0, y_foot), width=30, pages="body", size=8.5, weight=700, color="band", align="center"),
    )


# ---------------------------------------------------------------------------
# Callouts, Exercises, Chips, Marks, Composed Sheet Template
# ---------------------------------------------------------------------------
def callout_styles():
    lbl = {"fontFamily": SANS, "fontSize": pt(7.4), "fontWeight": 700, "textTransform": "uppercase", "letterSpacing": pt(1.5)}
    # A label tab has no case or tracking of its own (#2438): its face only.
    tab = {k: v for k, v in lbl.items() if k not in ("textTransform", "letterSpacing")}
    sans_body = {
        "fontFamily": SANS, "fontSize": pt(8.3), "lineHeight": pt(12.2), "color": col("ink"), "boldColor": col("ink"),
        "textAlign": "left", "hyphenation": False, "paragraphSpacing": True, "firstLineIndent": mm(0),
    }
    return [
        {
            "id": "try", "name": "Pruébalo", "title": "Pruébalo en el Sandbox",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": col("tint"), "border": {"enabled": False}, "borderRadius": mm(1.2),
            "padding": {"top": mm(3.4), "right": mm(3.8), "bottom": mm(3.2), "left": mm(3.8)},
            "icon": {"kind": "none"},
            "titleStyle": {**lbl, "color": col("band"), "gap": mm(1.6)},
            "body": sans_body,
            "lists": {"color": col("band")},
            "marginTop": pt(6), "marginBottom": pt(8), "keepTogether": True,
        },
        {
            "id": "concept", "name": "Idea clave", "title": "Idea clave",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": col("panel"), "border": {"enabled": False}, "borderRadius": mm(1.2),
            "padding": {"top": mm(3.4), "right": mm(3.8), "bottom": mm(3.2), "left": mm(3.8)},
            "icon": {"kind": "none"},
            "titleStyle": {**lbl, "color": col("band"), "gap": mm(1.6)},
            "body": sans_body,
            "lists": {"color": col("band")},
            "marginTop": pt(6), "marginBottom": pt(8), "keepTogether": True,
        },
        {
            "id": "syntax", "name": "Del Markdown a la página", "title": "En el Markdown",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": col("panel"), "border": {"enabled": False}, "borderRadius": mm(1.2),
            "padding": {"top": mm(3.4), "right": mm(3.8), "bottom": mm(3.2), "left": mm(3.8)},
            "icon": {"kind": "none"},
            "titleStyle": {**lbl, "color": col("main-color"), "gap": mm(1.6)},
            "body": sans_body,
            "lists": {"color": col("main-color")},
            "marginTop": pt(6), "marginBottom": pt(8), "keepTogether": True,
        },
        {
            "id": "note", "name": "Nota técnica", "title": "Nota técnica",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": {"hex": "#f4f2ec", "model": "hex"}, "border": {"enabled": False}, "borderRadius": mm(1.2),
            "padding": {"top": mm(3.4), "right": mm(3.8), "bottom": mm(3.2), "left": mm(3.8)},
            "icon": {"kind": "none"},
            "titleStyle": {**lbl, "color": col("ink"), "gap": mm(1.6)},
            "body": sans_body,
            "lists": {"color": col("ink")},
            "marginTop": pt(6), "marginBottom": pt(8), "keepTogether": True,
        },
        {
            "id": "quote", "name": "Cita destacada",
            "span": "column", "placement": "here",
            "backgroundEnabled": False, "border": {"enabled": False}, "borderRadius": mm(0),
            "padding": {"top": mm(1), "right": mm(0), "bottom": mm(2.2), "left": mm(-5.8)},
            "icon": {"kind": "glyph", "glyph": "“", "fontFamily": DISPLAY, "fontWeight": 800, "size": mm(22), "color": col("band"), "align": "top", "position": "inline"},
            "titleStyle": {"gap": mm(-1.5)},
            "body": {
                "fontFamily": DISPLAY, "fontSize": pt(13.8), "lineHeight": pt(18), "color": col("band"), "boldColor": col("ink"),
                "italicColor": col("band"), "textAlign": "left", "hyphenation": False, "paragraphSpacing": False, "firstLineIndent": mm(0),
            },
            "marginTop": pt(4), "marginBottom": pt(4), "keepTogether": True,
        },
        {
            "id": "figures", "name": "Cifras", "title": "En cifras",
            "span": "page", "placement": "here",
            "backgroundEnabled": True, "background": col("ink"), "border": {"enabled": False}, "borderRadius": mm(1.4),
            "padding": {"top": mm(4.2), "right": mm(6), "bottom": mm(3.8), "left": mm(6)},
            "icon": {"kind": "none"}, "columnGap": mm(8),
            "titleStyle": {**lbl, "color": col("gilt"), "gap": mm(3)},
            "body": {
                "fontFamily": SANS, "fontSize": pt(8.3), "lineHeight": pt(12.2), "color": col("mist"), "boldColor": col("white"),
                "italicColor": col("white"),
                "textAlign": "left", "hyphenation": False, "paragraphSpacing": True, "firstLineIndent": mm(0),
            },
            "marginTop": pt(4), "marginBottom": pt(8), "keepTogether": True,
        },
        {
            "id": "colophon", "name": "Colofón",
            "span": "column", "placement": "bottom",
            "backgroundEnabled": False, "border": {"enabled": False}, "borderRadius": mm(0),
            "padding": {"top": mm(0), "right": mm(0), "bottom": mm(0), "left": mm(0)},
            "icon": {"kind": "none"},
            "body": {
                "fontFamily": SANS, "fontSize": pt(7.6), "lineHeight": pt(11.4), "color": col("muted"), "boldColor": col("ink"),
                "textAlign": "left", "hyphenation": False, "paragraphSpacing": True, "firstLineIndent": mm(0),
            },
            "marginTop": pt(14), "marginBottom": pt(0), "keepTogether": True,
        },
        {
            "id": "aside", "name": "Aparte",
            "span": "column", "placement": "here",
            "backgroundEnabled": False, "border": {"enabled": False}, "borderRadius": mm(0),
            "padding": {"top": mm(0.4), "right": mm(0), "bottom": mm(0.6), "left": mm(0)},
            "icon": {"kind": "none"},
            "marker": {
                "kind": "shape", "shape": "dot", "size": mm(2.2), "color": col("gilt"), "align": "top", "gap": mm(3),
                "rule": {"enabled": True, "color": col("gilt"), "width": pt(0.75)},
            },
            "titleStyle": {**lbl, "color": col("ink"), "gap": mm(1.4)},
            "body": sans_body,
            "marginTop": pt(6), "marginBottom": pt(6), "keepTogether": True,
        },
        {
            "id": "exercise-card", "name": "Ejercicio",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": col("panel"), "border": {"enabled": False}, "borderRadius": mm(1.6),
            "padding": {"top": mm(3.2), "right": mm(3.5), "bottom": mm(3.2), "left": mm(3.5)},
            "icon": {"kind": "none"},
            "body": {**sans_body, "fontSize": pt(8.6)},
            "lists": {"color": col("band")},
            "marginTop": pt(4), "marginBottom": pt(7), "keepTogether": True,
        },
        {
            "id": "exercise-bank", "name": "Banco de palabras",
            "span": "column", "placement": "here",
            "backgroundEnabled": True, "background": col("white"), "border": {"enabled": True, "width": pt(0.5), "color": col("rule")}, "borderRadius": mm(1.2),
            "padding": {"top": mm(1.8), "right": mm(2.4), "bottom": mm(1.8), "left": mm(2.4)},
            "icon": {"kind": "none"},
            "body": {**sans_body, "textAlign": "left"},
            "marginTop": pt(5), "marginBottom": pt(0), "keepTogether": True,
        },
        {
            "id": "sheet-title", "name": "Título de ficha",
            "backgroundEnabled": False, "border": {"enabled": False}, "borderRadius": mm(0),
            "padding": {"top": mm(0), "right": mm(0), "bottom": mm(0), "left": mm(0)}, "icon": {"kind": "none"},
            "body": {**sans_body, "fontFamily": TEXT, "fontSize": pt(10.6), "lineHeight": pt(14.8)},
        },
        {
            "id": "sheet-card", "name": "Tarjeta de ficha",
            "backgroundEnabled": True, "background": col("panel"), "border": {"enabled": False}, "borderRadius": mm(1.4),
            "padding": {"top": mm(8.4), "right": mm(3.6), "bottom": mm(3.4), "left": mm(3.6)}, "icon": {"kind": "none"},
            "label": {
                **tab, "color": col("white"), "background": col("band"),
                "position": "top-left", "height": mm(5.2), "paddingX": mm(2.4), "inset": mm(3.6),
            },
            "body": {**sans_body, "fontFamily": TEXT, "fontSize": pt(8.3), "lineHeight": pt(11.8)},
        },
        {
            "id": "sheet-key", "name": "Clave de ficha",
            "backgroundEnabled": True, "background": col("tint"), "border": {"enabled": False}, "borderRadius": mm(1.2),
            "padding": {"top": mm(6.8), "right": mm(4), "bottom": mm(3.0), "left": mm(4)}, "icon": {"kind": "none"},
            "titleStyle": {**lbl, "color": col("band"), "gap": mm(1.4)},
            "label": {**tab, "color": col("band"), "background": col("tint"), "position": "top-left", "height": mm(4.8), "paddingX": mm(0), "inset": mm(4)},
            "body": {**sans_body, "fontSize": pt(8.1), "lineHeight": pt(11.6)},
        },
    ]


def sheet_template():
    return {
        "id": "sheet",
        "name": "Ficha de consulta",
        "decoration": {
            "elements": [
                box_el("sheetBand", "band", at("bleed", "top-left"), height=5),
                box_el("sheetGilt", "gilt", at("#sheetBand", "below"), width={"to": "bleed", "edge": "right"}, height=0.6),
                rule_el("sheetRule", "band", at("#title", "below"), offset=(0, 2.2), width=36, thickness=2),
            ]
        },
        "frames": [
            {"name": "title", "takes": "h2", "style": "sheet-title", "width": "fill", "placement": {"anchor": at("container", "top-left")}},
            {"name": "lead", "flow": True, "style": "sheet-title", "width": "fill", "placement": {"anchor": at("#title", "below"), "offset": {"y": mm(4.5)}}},
            {"name": "card", "style": "sheet-card", "width": "fill", "minHeight": mm(66)},
            {"name": "key", "style": "sheet-key", "width": "fill", "placement": {"anchor": at("container", "bottom-left")}},
        ],
        "groups": [
            {
                "name": "cards",
                "kind": "grid",
                "columns": 3,
                "columnGap": mm(5),
                "rowGap": mm(5),
                "rowAlign": "stretch",
                "repeat": {"frames": ["card"]},
                "placement": {"anchor": at("#lead", "below"), "offset": {"y": mm(5.5)}, "size": {"width": "fill", "height": "auto"}},
            }
        ],
    }


# ---------------------------------------------------------------------------
# Tables (semantic data resources)
# ---------------------------------------------------------------------------
def make_table(tid, caption, headers, rows, col_widths, alignments=None, span="column", position="auto", note=None):
    aligns = alignments or ["left"] * len(headers)
    model_rows = [[{"content": h, "isHeader": True, "align": aligns[i]} for i, h in enumerate(headers)]]
    for r in rows:
        model_rows.append([{"content": c, "align": aligns[i]} for i, c in enumerate(r)])
    res = {
        "id": tid,
        "typeId": "table",
        "kind": "table",
        "caption": caption,
        "placement": {"position": position, "span": span},
        "table": {"model": {"headerRowCount": 1, "columnWidths": col_widths, "rows": model_rows}},
    }
    if note:
        res["note"] = note
    return res


def build_resources():
    svg_figs = [
        ("guide-cover", "resources/guide-cover.svg", "Ilustración de cubierta de la Guía de Postext.", "Pliego abierto sobre fondo nocturno con líneas de palabras justificadas, rejilla de línea base y marcas de corte doradas.", "page", "auto"),
        ("web-vs-editorial", "resources/web-vs-editorial.svg", "Maquetación de interfaz en CSS frente a maquetación editorial en Postext: desplazamiento libre frente a páginas con rejilla compartida y columnas equilibradas.", "Comparación lado a lado entre una ventana de navegador con scroll continuo y un pliego editorial de dos páginas compuesto por Postext.", "page", "top"),
        ("pipeline-architecture", "resources/pipeline-architecture.svg", "Tubería completa del motor: Markdown, configuración y recursos se analizan, miden sin DOM y convergen en un árbol virtual (VDT) que alimenta las cuatro salidas.", "Diagrama de flujo con tres entradas, un núcleo de cuatro fases con bucle de convergencia, el árbol virtual VDT y cuatro salidas.", "page", "top"),
        ("measurement-speed", "resources/measurement-speed.svg", "Medir texto sobre canvas con caché aritmética evita los reflows del DOM y acelera la composición entre 300 y 600 veces.", "Gráfico comparativo de tiempos de medición entre el DOM del navegador y el medidor sobre canvas de Postext.", "column", "auto"),
        ("convergence-loop", "resources/convergence-loop.svg", "El bucle de convergencia coloca, comprueba conflictos (viudas, pies, saltos) y ajusta hasta estabilizar la geometría del libro.", "Ciclo de cuatro pasos: colocar, comprobar, ajustar conflictos y converger en un máximo de cinco vueltas.", "column", "auto"),
        ("markdown-to-page", "resources/markdown-to-page.svg", "Del Markdown enriquecido a la página compuesta: cada marca semántica del texto origina su equivalente visual según la configuración.", "Editor de Markdown a la izquierda conectado mediante flechas a una página de dos columnas con apertura, cita, figura flotante y nota al pie.", "page", "top"),
        ("knuth-plass-comparison", "resources/knuth-plass-comparison.svg", "Arriba: el corte voraz línea a línea crea ríos blancos y palabras sueltas; Knuth–Plass optimiza el párrafo entero. Abajo: el modelo de cajas, gomas y penalizaciones.", "Comparación visual entre un párrafo con corte voraz y otro optimizado con Knuth-Plass, junto a la anatomía de cajas, gomas y penalizaciones.", "page", "top"),
        ("widow-orphan-runt", "resources/widow-orphan-runt.svg", "Los tres defectos clásicos que Postext controla de serie: línea huérfana al pie, línea viuda en cabeza y palabra suelta al final de párrafo.", "Tres miniaturas de columna señalando en bermellón una línea huérfana, una viuda y una línea corta.", "column", "auto"),
        ("cjk-composition", "resources/cjk-composition.svg", "Composición en chino y japonés: cuadrícula por carácter, compresión de puntuación Kaiming, márgenes de puntuación colgante y composición vertical.", "Ejemplos de composición horizontal y vertical en escritura CJK con marcas de puntuación y cuadrícula.", "page", "top"),
        ("page-geometry-spread", "resources/page-geometry-spread.svg", "Anatomía de un pliego editorial en Postext: corte, sangrado, márgenes en espejo, medianil, cabecera viva y rejilla de línea base compartida.", "Esquema acotado de una doble página par e impar con sangrado, márgenes espejo, columnas y rejilla.", "page", "top"),
        ("column-structures", "resources/column-structures.svg", "Las tres estructuras de columna del motor: una columna para lectura continua, dos columnas para manuales y columna y media con lateral de flotantes.", "Tres miniaturas de página mostrando maquetación de una columna, dos columnas y columna y media.", "page", "top"),
        ("baseline-and-balance", "resources/baseline-and-balance.svg", "La rejilla de línea base alinea ambos lados del medianil y el equilibrado de columnas elimina los huecos desiguales al pie.", "Comparación antes y después de activar la rejilla de línea base y el equilibrado de columnas.", "column", "auto"),
        ("float-placement-safezone", "resources/float-placement-safezone.svg", "Izquierda: orden en que Postext busca hueco para un flotante tras su cita. Derecha: cómo la zona segura permite recortar una foto sin dañar el motivo.", "Diagrama de colocación ordenada de flotantes en dos páginas y ejemplo de fotografía con rectángulo de zona segura.", "page", "top"),
        ("vector-rosette", "resources/vector-rosette.svg", "Roseta vectorial con curvas de Bézier, trazos finos y microtexto de 2,5 pt: se dibuja como trazado nativo en el PDF sin pasar por mapa de bits.", "Roseta geométrica de pétalos curvos y anillos finos con microtexto en su base.", "column", "auto"),
        ("vector-chart", "resources/vector-chart.svg", "Gráfico vectorial SVG: sus ejes, trazos y etiquetas siguen siendo texto real seleccionable y buscable dentro del PDF final.", "Gráfico de área con curva discontinua y etiquetas de texto nativo.", "column", "auto"),
        ("vector-clip", "resources/vector-clip.svg", "Trazado de recorte vectorial, tres círculos translúcidos y una estrella reutilizada cinco veces: transparencia y máscaras nativas en PDF.", "Tres círculos de color semitransparentes dentro de un recorte con cinco estrellas.", "column", "auto"),
        ("book-anatomy-editions", "resources/book-anatomy-editions.svg", "Arriba: las seis funciones de página de un libro. Abajo: cómo un solo archivo .postext combina una base común con capas ligeras por idioma y escritura.", "Secuencia de seis tipos de página y esquema de configuración por capas hacia ediciones en latín, árabe y CJK.", "page", "top"),
        ("composed-template-flow", "resources/composed-template-flow.svg", "Cómo nace una página compuesta: una plantilla sin palabras define los marcos y el Markdown rellena cada ranura con su contenido.", "Tres columnas: plantilla con marcos vacíos, bloque page/frame en Markdown y página compuesta final.", "page", "top"),
        ("overflow-cascade", "resources/overflow-cascade.svg", "Cascada de cuatro pasos que ejecuta Postext cuando el contenido supera la altura inicial de un marco en una página compuesta.", "Cuatro pasos numerados: crecer y empujar, ceder espacio, ajuste fino y continuación en marco enlazado.", "column", "auto"),
        ("sandbox-ui", "resources/sandbox-ui.svg", "El espacio de trabajo del Sandbox: barra de siete paneles, editor de Markdown sincronizado, seis vistas en vivo y panel de Revisión.", "Interfaz del Sandbox con barra lateral, editor de código, vista previa en pliego y lista de comprobaciones.", "page", "top"),
        ("epub-renditions", "resources/epub-renditions.svg", "Un mismo libro, dos EPUB 3: maquetación fija para obras visuales y libro fluido adaptable para lectores electrónicos.", "Comparación entre una tableta con EPUB de maquetación fija y dos dispositivos con EPUB fluido.", "page", "top"),
        ("die-cut", "resources/die-cut.svg", "Troquelado en página: el texto rodea la ventana, el reverso refleja el recorte en espejo y Folio muestra el hueco atravesando varias hojas.", "Tres vistas de una página troquelada: anverso con ventana, las dos caras en espejo y pila de hojas perforadas.", "page", "auto"),
        ("print-cover-imposition", "resources/print-cover-imposition.svg", "Pliego completo de cubierta para imprenta: solapas, contracubierta, lomo calculado según el calibre real del papel y cubierta con barniz y tinta oro.", "Esquema plano de imposición de cubierta con marcas de plegado, sangrado, lomo automático y reserva de barniz.", "page", "top"),
        ("bundle-ecosystem", "resources/bundle-ecosystem.svg", "El archivo abierto .postext reúne configuración, capítulos, recursos y fuentes para alimentar el Sandbox, la CLI, Word/InDesign y agentes IA.", "Estructura interna de un paquete .postext conectada a los cuatro flujos de trabajo principales.", "page", "top"),
        ("dev-integration-arch", "resources/dev-integration-arch.svg", "Frontera de responsabilidad: tu aplicación conserva usuarios, permisos y base de datos; el núcleo postext calcula páginas, geometría, marcas y salidas.", "Diagrama de arquitectura conectando tu aplicación, el núcleo postext y las tres capas de visor, edición en página y salidas de servidor.", "page", "top"),
        ("dev-geometry-anchors", "resources/dev-geometry-anchors.svg", "Correspondencia bidireccional entre los índices UTF-16 del Markdown y las cajas exactas en página, junto con los cuatro estados de resolveAnchor.", "Panel izquierdo con índices UTF-16 y contexto de ancla, flechas bidireccionales de geometría, página maquetada a la derecha y cuatro estados de resolución abajo.", "page", "top"),
        ("dev-annotation-marks", "resources/dev-annotation-marks.svg", "Espécimen visual de los siete tipos de marca de layoutAnnotations sobre una página maquetada, con colisiones y banderines de margen resueltos solos.", "Miniatura de página con resaltado, subrayado, tachado, sustitución, inserción, recuadro y dos notas apiladas en el margen exterior junto a su leyenda de colores.", "page", "top"),
        ("dev-editing-loop", "resources/dev-editing-loop.svg", "Ciclo completo de edición en página: applyEdit actualiza el Markdown y el historial mientras la vía rápida por adelantado y el Web Worker pintan sin parpadeos.", "Flujo desde el evento edit hasta applyEdit, dividido en previsión local de 8,3 ms y Web Worker con tapesKey, convergiendo en setDocument.", "page", "top"),
        ("dev-server-prod", "resources/dev-server-prod.svg", "Izquierda: ejecución en Node con Skia y la CLI en CI/CD. Derecha: ventana deslizante de memoria en el visor con overscan = 2.", "Dos paneles: tubería de servidor con Node y CLI a la izquierda y diagrama de ventana pintada de seis páginas activas a la derecha.", "page", "top"),
    ]

    resources = []
    for fid, fpath, cap, alt, span, pos in svg_figs:
        resources.append({
            "id": fid,
            "typeId": "figure",
            "kind": "svg",
            "file": fpath,
            "caption": cap,
            "altText": alt,
            "placement": {"position": pos, "span": span},
        })

    # Comic strip panels (shared art, text-free, lettered by the engine)
    resources.extend([
        {
            "id": "strip-proof", "typeId": "figure", "kind": "bitmap", "file": "resources/strip-proof.jpg",
            "width": 800, "height": 800, "caption": "",
            "altText": "Una editora con gafas sostiene una prueba impresa y señala al pie de la página; un diseñador se inclina a mirar.",
            "safeArea": {"x": 0.22, "y": 0.16, "width": 0.57, "height": 0.6},
            "anchors": [
                {"id": "editor", "x": 0.37, "y": 0.34, "face": {"x": 0.24, "y": 0.18, "width": 0.22, "height": 0.21}},
                {"id": "designer", "x": 0.66, "y": 0.35, "face": {"x": 0.58, "y": 0.16, "width": 0.19, "height": 0.23}},
            ],
        },
        {
            "id": "strip-screen", "typeId": "figure", "kind": "bitmap", "file": "resources/strip-screen.jpg",
            "width": 800, "height": 800, "caption": "",
            "altText": "El diseñador señala una pantalla con dos columnas equilibradas mientras la editora sonríe detrás.",
            "safeArea": {"x": 0.13, "y": 0.05, "width": 0.46, "height": 0.6},
            "anchors": [
                {"id": "editor", "x": 0.23, "y": 0.19, "face": {"x": 0.15, "y": 0.06, "width": 0.15, "height": 0.16}},
                {"id": "designer", "x": 0.48, "y": 0.41, "face": {"x": 0.41, "y": 0.26, "width": 0.16, "height": 0.19}},
            ],
        },
        {
            "id": "strip-book", "typeId": "figure", "kind": "bitmap", "file": "resources/strip-book.jpg",
            "width": 800, "height": 800, "caption": "",
            "altText": "Primer plano de las manos de la editora abriendo un libro recién impreso sobre la mesa.",
            "safeArea": {"x": 0.3, "y": 0.3, "width": 0.45, "height": 0.5},
            "anchors": [{"id": "sfx", "x": 0.45, "y": 0.55}],
        },
    ])

    # Official Spanish HLS videos
    resources.extend([
        {
            "id": "postext-showreel", "typeId": "video", "kind": "video",
            "video": {"source": "file", "url": "https://postext-media.a2r-crew.workers.dev/showreel/v1/es/master.m3u8", "format": "hls", "width": 1920, "height": 1080, "duration": 137.12, "player": {"autoplay": True}},
            "placement": {"position": "auto", "span": "column"},
            "caption": "Postext en dos minutos: recorrido visual por la composición de una página, el Sandbox y las salidas. En Folio se reproduce al pulsar; en papel lo abre el código QR.",
            "altText": "Tarjeta final del vídeo de presentación de Postext con el lema «El tipógrafo programable para la web».",
            "poster": "resources/postext-showreel.poster.jpg", "width": 1280, "height": 720,
        },
        {
            "id": "skill-tutorial", "typeId": "video", "kind": "video",
            "video": {"source": "file", "url": "https://postext-media.a2r-crew.workers.dev/tutorial/v1/es/master.m3u8", "format": "hls", "width": 1920, "height": 1080, "duration": 308.1, "player": {"autoplay": True}},
            "placement": {"position": "auto", "span": "column"},
            "caption": "El skill postext-port en acción: un agente migra un libro ya maquetado a Postext capítulo a capítulo y revisa cada página renderizada.",
            "altText": "Fotograma del tutorial del skill postext-port junto a la carpeta del proyecto.",
            "poster": "resources/skill-tutorial.poster.jpg", "width": 1280, "height": 720,
        },
    ])

    # Crisp didactic tables
    resources.extend([
        make_table(
            "feature-comparison",
            "Qué exige la maquetación editorial y qué ofrece cada tecnología.",
            ["Capacidad editorial", "CSS", "Postext"],
            [
                ["Columnas equilibradas con su contenido", "Parcial", "**Sí**"],
                ["Control de huérfanas, viudas y líneas cortas", "Desigual", "**Sí**"],
                ["Corte óptimo de párrafo (Knuth–Plass)", "No", "**Sí**"],
                ["Flotantes que nunca anteceden a su cita", "No", "**Sí**"],
                ["Rejilla de línea base entre columnas", "No", "**Sí**"],
                ["Cabeceras vivas, folios e índice automático", "No", "**Sí**"],
                ["PDF/X de imprenta y EPUB 3 desde la misma fuente", "No", "**Sí**"],
            ],
            [0.62, 0.19, 0.19],
            ["left", "center", "center"],
            span="column",
        ),
        make_table(
            "tools-comparison",
            "Cómo encaja Postext frente a las herramientas editoriales clásicas.",
            ["Herramienta", "Control editorial", "En la web", "Incrustable", "Código abierto"],
            [
                ["Procesador de texto", "Básico", "Parcial", "No", "Parcial"],
                ["Adobe InDesign", "Completo", "No", "No", "No"],
                ["LaTeX", "Completo", "No", "No", "Sí"],
                ["CSS paginado", "Parcial", "Sí", "Parcial", "Sí"],
                ["**Postext**", "**Completo**", "**Sí**", "**Sí**", "**Sí (MIT)**"],
            ],
            [0.28, 0.22, 0.16, 0.17, 0.17],
            ["left", "left", "center", "center", "center"],
            span="page",
        ),
        make_table(
            "document-format",
            "Guía rápida de las extensiones de Markdown enriquecido de Postext.",
            ["Sintaxis", "Para qué sirve"],
            [
                ["`# Título {lead=\"…\"}`", "Atributos en títulos: entradilla, resumen de índice o estilo propio"],
                ["`:ref{id=\"fig-1\"}`", "Cita una figura, tabla o sección; incorpora el flotante la primera vez"],
                ["`::resource{id=\"…\"}`", "Inserta una figura, tabla u ornamento en el punto exacto del flujo"],
                ["`:::callout{type=\"…\"}`", "Recuadro con estilo propio; admite anidamiento y `:::columns` dentro"],
                ["`:::part{number palette}`", "Abre una portadilla de parte y cambia el color de parte del libro"],
                ["`::::page{template}`", "Página compuesta con marcos `:::frame{slot=\"…\"}` y mapas rotulados"],
                ["`:::exercise` / `:::strip`", "Ejercicios corregibles (12 clases) y tiras o páginas de cómic rotuladas"],
                ["`:::toc` / `:::index`", "Índice general e índice analítico autogenerados con folios reales"],
                ["`[^nota]` y `[^nota]:`", "Notas al pie de columna o al final del capítulo, numeradas solas"],
                ["`:chip[…]` / `:mark[…]`", "Teclas, estados en línea, resaltados y muestras `:swatch{color}`"],
                ["`$…$` / `$$…$$` / ` ```abc `", "Fórmulas matemáticas vectoriales y partituras musicales grabadas"],
                ["`:::pagebreak` / `:::space`", "Saltos con paridad opcional y espacio vertical en líneas de rejilla"],
            ],
            [0.34, 0.66],
            ["left", "left"],
            span="page",
            position="top",
        ),
        make_table(
            "preset-sizes",
            "Formatos de página predefinidos en Postext y su uso editorial habitual.",
            ["Formato", "Dimensiones", "Uso habitual"],
            [
                ["Bolsillo", "110 × 170 mm", "Guías de bolsillo y narrativa compacta"],
                ["Novela", "150 × 230 mm", "Novelas, ensayos y no ficción general"],
                ["Manual", "170 × 240 mm", "Libros técnicos, académicos y de texto"],
                ["Revista / Guía", "210 × 280 mm", "Revistas, catálogos y esta misma guía"],
                ["A4 / Carta", "210 × 297 mm", "Informes corporativos y documentación"],
            ],
            [0.24, 0.28, 0.48],
            ["left", "left", "left"],
            span="column",
        ),
        make_table(
            "placement-options",
            "Campos de colocación que gobiernan cada figura, tabla o vídeo.",
            ["Campo", "Valores principales", "Efecto en la página"],
            [
                ["`position`", "`auto` · `top` · `bottom` · `here`", "Flota al mejor hueco o fija en el punto exacto"],
                ["`span`", "`column` · `page` · `side`", "Ancho de una columna, toda la página o lateral"],
                ["`width`", "`0–1` o medida (`80 mm`)", "Fracción del hueco o ancho absoluto"],
                ["`plate`", "`true` · `bleed` · `false`", "Lámina en página propia o a sangre completa"],
                ["`wrap`", "`left` · `right` · `contour`", "Texto rodeando la caja o la silueta recortada"],
                ["`safeArea`", "`{x, y, width, height}`", "Rectángulo protegido al adaptar altura de columna"],
            ],
            [0.20, 0.34, 0.46],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "edition-layers",
            "Cómo adapta un mismo libro sus reglas a cinco escrituras distintas.",
            ["Ediciones", "Escritura y sentido", "Ajustes propios en localized.<idioma>"],
            [
                ["ES, EN, FR, DE, IT, PT, CA", "Latina · izquierda a derecha", "Idioma, guionado y textos de diseño (42 campos)"],
                ["Griego y ruso", "Griega / Cirílica · izq. a der.", "Familias con glifos griegos y cirílicos (~115 campos)"],
                ["Árabe (`ar`)", "Árabe · derecha a izq. · lomo der.", "Dirección RTL, kashida, fuentes árabes y sin cursiva"],
                ["Chino (`zh-Hans`)", "Han · vertical u horizontal", "Cuadrícula por carácter, puntuación Kaiming y fuentes CJK"],
                ["Japonés (`ja`)", "Kana y kanji · vertical · lomo der.", "Reglas JLReq, furigana, boten y ordenación gojuon"],
            ],
            [0.26, 0.30, 0.44],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "exercise-types",
            "Las doce clases de ejercicio que Postext compone en papel y corrige en pantalla.",
            ["Familia", "Clases incluidas", "Qué construye el motor"],
            [
                ["Selección", "Opción múltiple · Verdadero/falso", "Círculos o casillas, letras y corrección inmediata"],
                ["Completar", "Huecos · Banco de palabras · En línea", "Renglones de ancho uniforme y banco barajado"],
                ["Relación", "Emparejar · Clasificar · Ordenar", "Puntos de unión, columnas y fichas reordenables"],
                ["Texto libre", "Marcar palabras · Respuesta abierta", "Pautas de escritura y modelo para el profesor"],
                ["Pasatiempo y cálculo", "Sopa de letras · Crucigrama · Operaciones", "Cuadrículas generadas automáticamente y solución"],
            ],
            [0.20, 0.38, 0.42],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "output-targets",
            "Qué conserva cada una de las cinco salidas que nacen del mismo árbol virtual (VDT).",
            ["Salida", "Uso principal", "Qué aporta de serie"],
            [
                ["Canvas", "Edición viva en el Sandbox", "Zoom 400 %, pliegos, rejilla y salto al Markdown"],
                ["HTML", "Lectura web y cursos", "Texto seleccionable, enlaces, vídeos y ejercicios vivos"],
                ["PDF / PDF-UA", "Imprenta y documento accesible", "Vectores, etiquetas accesibles, formularios y PDF/X"],
                ["EPUB 3", "Tabletas y lectores e-ink", "Modo fijo idéntico al impreso o libro fluido adaptable"],
                ["SCORM", "Plataformas como Moodle", "Seguimiento de páginas, calificación e intentos"],
            ],
            [0.18, 0.32, 0.50],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "paper-stocks",
            "Los papeles físicos que simula Folio 3D y cómo determinan el grosor real del libro.",
            ["Papel", "Gramaje", "Calibre", "Acabado", "Uso editorial"],
            [
                ["Offset sin estucar", "90 g/m²", "113 µm", "Mate natural", "Libros, informes y manuales"],
                ["Ahuesado de volumen", "80 g/m²", "128 µm", "Cálido con mano", "Novela y ensayo literario"],
                ["Estucado mate", "115 g/m²", "115 µm", "Mate sedoso", "Libros de texto y fotografía"],
                ["Estucado seda", "135 g/m²", "104 µm", "Satinado", "Catálogos y revistas"],
                ["Estucado brillo", "170 g/m²", "125 µm", "Brillo alto", "Cubiertas y esta misma guía"],
                ["Biblia", "40 g/m²", "44 µm", "Fino opaco", "Diccionarios y clásicos extensos"],
                ["Cartón infantil", "1250 g/m²", "2000 µm", "Rígido", "Libros de cartón y troquelados"],
            ],
            [0.26, 0.14, 0.14, 0.20, 0.26],
            ["left", "right", "right", "left", "left"],
            span="page",
        ),
        make_table(
            "cli-commands",
            "Órdenes esenciales de la línea de comandos de Postext (`postext`).",
            ["Orden", "Qué hace"],
            [
                ["`postext build libro/ --watch`", "Compone en vivo y guarda JPEGs cada vez que guardas un capítulo"],
                ["`postext pdf libro/ --pdfx`", "Genera PDF listo para imprenta con perfil CMYK, tintas y sangrado"],
                ["`postext epub libro/ --reflow`", "Exporta EPUB 3 fluido o de maquetación fija listo para distribución"],
                ["`postext check libro/ --json`", "Ejecuta todas las reglas de Revisión y devuelve avisos por línea"],
                ["`postext cover libro/`", "Genera el pliego plano de cubierta con el lomo calculado"],
                ["`postext docx` / `postext idml`", "Intercambia el libro con Word o InDesign conservando estilos"],
            ],
            [0.38, 0.62],
            ["left", "left"],
            span="column",
        ),
        make_table(
            "development-phases",
            "Estado del proyecto Postext: qué ya está en producción y qué viene a continuación.",
            ["Fase", "Disponible hoy", "En curso"],
            [
                ["1 · Fundamentos", "Modelo de datos, analizador, medición sin DOM y arquitectura de plugins", "Refinamiento de API pública estable"],
                ["2 · Maquetación", "Columnas, flotantes, tablas partidas, páginas compuestas, cómics y música", "Texto a ambos lados de una figura central"],
                ["3 · Tipografía global", "Knuth–Plass WASM, 9 idiomas, CJK vertical, árabe RTL, matemáticas y notas", "Notas marginales sincronizadas"],
                ["4 · Producción", "Canvas, HTML, PDF/UA, PDF/X, tintas, troqueles, Folio 3D, EPUB 3 y SCORM", "Colaboración en tiempo real y más presets"],
            ],
            [0.22, 0.48, 0.30],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "dev-entrypoints",
            "Puntos de entrada de los paquetes `postext` y `postext-viewer` y sus funciones clave.",
            ["Entrada", "Para qué sirve", "Símbolos principales"],
            [
                ["`postext`", "Composición, carga de fuentes e imágenes y geometría", "`buildDocument`, `prepareFonts`, `rangeRects`, `wordAt`"],
                ["`postext/geometry`", "Primitivas de geometría y cursor personalizado", "`caretRect`, `moveCaret`, `blockFrameMatrix`"],
                ["`postext/annotate`", "Anclas, ediciones y marcas (navegador, worker y Node)", "`textAnchor`, `resolveAnchor`, `applyEdits`, `layoutAnnotations`"],
                ["`postext/worker`", "Composición en Web Worker sin bloquear la interfaz", "`createLayoutWorker`, `prepareFonts`, `registerFonts`"],
                ["`postext/bundle`", "Lectura y escritura de `.postext` y migraciones", "`openBundle`, `createBundle`, `buildBundle`, `migrateConfig`"],
                ["`postext-viewer`", "Visor desplazable, selección, marcas y capas", "`createViewer`, `DEFAULT_LABELS`, `viewerStyles`"],
                ["`postext-viewer/react`", "Componente React del visor de páginas", "`<PostextViewer>`"],
                ["`postext-viewer/markdown`", "Escritura de ediciones sobre Markdown con escapes", "`applyEdit`, `escapeText`, `escapeLine`"],
                ["`postext-viewer/editor`", "Editor llave en mano con worker e historial", "`createPageEditor`, `createHistory`, `groupOf`"],
                ["`postext-viewer/editor/react`", "Componente React del editor de páginas", "`<PageEditor>`"],
                ["`postext-viewer/styles.css`", "CSS estático independiente para CSP estricta", "Se combina con `injectStyles: false`"],
            ],
            [0.27, 0.36, 0.37],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "dev-anchor-states",
            "Los cuatro estados que devuelve `resolveAnchor()` y la respuesta recomendada.",
            ["Estado", "Significado y acción en tu sistema"],
            [
                ["`exact`", "Mismas posiciones y palabras: dibuja la marca sin cambios"],
                ["`moved`", "Desplazada pero única por contexto: actualiza el ancla guardada"],
                ["`ambiguous`", "Varias coincidencias (`candidates`): pide elegir al usuario"],
                ["`orphaned`", "Pasaje eliminado: conserva el hilo mostrando `anchor.text`"],
            ],
            [0.28, 0.72],
            ["left", "left"],
            span="column",
        ),
        make_table(
            "dev-mark-kinds",
            "Los siete tipos de marca de `layoutAnnotations()` (`ANNOTATION_KINDS`).",
            ["Tipo", "Aspecto visual en la página", "Campos principales"],
            [
                ["`highlight`", "Velo translúcido (opacidad 0,35 por defecto)", "`range`, `color`"],
                ["`underline`", "Trazo bajo la línea de base (o derecha en vertical)", "`range`, `color`"],
                ["`strike`", "Tachado que cruza el centro óptico de minúsculas", "`range`, `color`"],
                ["`replace`", "Tachado con el texto nuevo encima en una pastilla", "`range`, `text`, `color`"],
                ["`insert`", "Cuña inferior en `range.start` con `text` encima", "`range.start`, `text`, `color`"],
                ["`note`", "Tinte suave y banderín apilado en el margen", "`range`, `label`, `color`"],
                ["`box`", "Contorno rectangular con respiro interior", "`range`, `color`"],
            ],
            [0.18, 0.52, 0.30],
            ["left", "left", "left"],
            span="page",
        ),
        make_table(
            "dev-perf-budgets",
            "Tiempos de referencia medidos en Chrome sobre Apple M4 (capítulo de 27 páginas).",
            ["Operación", "Medición"],
            [
                ["Repintar 1 página cambiada", "1,1 ms"],
                ["`setDocument()` (sin pintar)", "0,7 ms"],
                ["Comparar 27 páginas enteras", "3,0 ms"],
                ["Tecla con Layout Ahead (194/200)", "8,3 ms med."],
                ["Tecla esperando al worker (6/200)", "32,4 ms med."],
                ["Worker completo (5 / 39 páginas)", "20 / 83–110 ms"],
                ["Knuth–Plass WASM frente a TS", "~15 % más rápido"],
            ],
            [0.64, 0.36],
            ["left", "right"],
            span="column",
        ),
        make_table(
            "dev-csp-rules",
            "Directivas de Política de Seguridad de Contenidos (CSP) recomendadas en producción.",
            ["Directiva CSP", "Cuándo y para qué hace falta"],
            [
                ["`style-src 'nonce-…'`", "Si el visor inyecta su `<style>`; evítala con `injectStyles: false` + CSS estático"],
                ["`script-src 'wasm-unsafe-eval'`", "Activa Knuth–Plass WASM (30 KB), HarfBuzz (PDF) y Verovio (música)"],
                ["`worker-src 'self' blob:`", "Necesaria para el puente `blob:` cuando `createLayoutWorker` carga desde CDN"],
                ["`img-src 'self' blob:`", "Decodificación de SVG mediante URL de objeto y rutas de `bundleImageUrl()`"],
                ["`font-src` / `connect-src`", "Origen de tus fuentes y descarga de perfiles CMYK o `harfbuzz.wasm` en navegador"],
            ],
            [0.34, 0.66],
            ["left", "left"],
            span="page",
        ),
    ])

    return resources


# ---------------------------------------------------------------------------
# Font discovery (from drafts/postext-guide-v2/fonts/)
# ---------------------------------------------------------------------------
def build_fonts():
    family_map = {
        "lora": "Lora",
        "fraunces": "Fraunces",
        "geist": "Geist",
        "bricolagegrotesque": "Bricolage Grotesque",
        "geistmono": "Geist Mono",
        "guidelevels": "Guide Levels",
        "guidelevelsnarrow": "Guide Levels Narrow",
    }
    grouped = {name: [] for name in family_map.values()}
    for f in sorted(FONTS_DIR.glob("*.woff2")):
        m = re.match(r"^([a-z]+)-(\d+)-(normal|italic)\.woff2$", f.name)
        if not m:
            continue
        key, weight, style = m.groups()
        fam = family_map.get(key)
        if fam:
            grouped[fam].append({"weight": int(weight), "style": style, "file": f"fonts/{f.name}"})
    return [{"name": name, "variants": variants} for name, variants in grouped.items() if variants]


# ---------------------------------------------------------------------------
# Chapter discovery (from chapters/es/*.md)
# ---------------------------------------------------------------------------
def discover_chapters(locale: str = "es"):
    cdir = CHAPTERS_ROOT / locale
    out = []
    for f in sorted(cdir.glob("*.md")):
        txt = f.read_text(encoding="utf-8")
        title = f.stem
        for line in txt.splitlines():
            if line.startswith("# "):
                # strip trailing {...} attribute block
                t = re.sub(r"\s*\{[^}]*\}\s*$", "", line[2:]).strip()
                if t:
                    title = t
                    break
        out.append({"title": title, "file": f"chapters/{locale}/{f.name}"})
    return out


# ---------------------------------------------------------------------------
# Full PostextConfig
# ---------------------------------------------------------------------------
def build_config():
    gilt_spot = {
        "hex": COLOURS["gilt"],
        "model": "spot",
        "spot": {"name": "PANTONE 871 C", "cmyk": {"c": 15, "m": 38, "y": 100, "k": 3}, "finish": {"kind": "metallic"}},
    }
    palette_entries = [
        {"id": k, "name": PALETTE_NAMES_ES[k], "value": gilt_spot if k == "gilt" else {"hex": v, "model": "hex"}}
        for k, v in COLOURS.items()
    ]

    contents_style = {
        "id": "contents",
        "name": "Índice",
        "numbered": False,
        "toc": False,
        "span": "page",
        "dropCap": False,
        "breakBefore": {"enabled": True, "parity": "even"},
        "advancedDesign": front_opener(),
        "layout": {"layoutType": "single"},
        "margins": {"top": mm(24), "bottom": mm(21), "left": mm(M_INNER), "right": mm(M_OUTER)},
    }

    front_double_style = {
        "id": "front-double",
        "name": "Preliminar a dos columnas",
        "numbered": False,
        "toc": False,
        "span": "page",
        "dropCap": False,
        "breakBefore": {"enabled": True, "parity": "odd"},
        "advancedDesign": front_opener(),
        "layout": {"layoutType": "double", "gutterWidth": mm(GUTTER)},
        "margins": {"top": mm(24), "bottom": mm(21), "left": mm(M_INNER), "right": mm(M_OUTER)},
    }

    index_style = {
        "id": "index",
        "name": "Índice analítico",
        "numbered": False,
        "toc": True,
        "span": "page",
        "dropCap": False,
        "breakBefore": {"enabled": True, "parity": "always-odd"},
        "advancedDesign": front_opener(),
        "layout": {"layoutType": "double", "gutterWidth": mm(GUTTER)},
    }

    glossary_style = {
        "id": "glossary",
        "name": "Glosario",
        "numbered": False,
        "toc": True,
        "span": "page",
        "dropCap": False,
        "breakBefore": {"enabled": True, "parity": "always-odd"},
        "advancedDesign": front_opener(),
        "layout": {"layoutType": "double", "gutterWidth": mm(GUTTER)},
    }

    cover_styles = [
        {"id": "cover-title", "name": "Título cubierta", "fontFamily": DISPLAY, "fontSize": pt(66), "lineHeight": pt(66), "fontWeight": 700, "textAlign": "left", "color": col("white"), "hyphenation": False, "firstLineIndent": mm(0)},
        {"id": "cover-subtitle", "name": "Subtítulo cubierta", "fontFamily": TEXT, "fontSize": pt(15), "lineHeight": pt(19), "italic": True, "textAlign": "left", "color": col("white"), "marginTop": pt(10), "hyphenation": False, "firstLineIndent": mm(0)},
        {"id": "cover-author", "name": "Autor cubierta", "fontFamily": SANS, "fontSize": pt(9), "lineHeight": pt(12), "fontWeight": 600, "textAlign": "left", "color": col("gilt"), "letterSpacing": pt(1.6), "textTransform": "uppercase", "marginTop": pt(14), "hyphenation": False, "firstLineIndent": mm(0)},
        {"id": "cover-blurb", "name": "Texto contracubierta", "fontFamily": TEXT, "fontSize": pt(12), "lineHeight": pt(17), "textAlign": "left", "color": col("white"), "hyphenation": False, "firstLineIndent": mm(0)},
        {"id": "cover-licence", "name": "Licencia contracubierta", "fontFamily": SANS, "fontSize": pt(8), "lineHeight": pt(11), "fontWeight": 600, "textAlign": "left", "color": col("mist"), "letterSpacing": pt(1.2), "textTransform": "uppercase", "marginTop": pt(16), "hyphenation": False, "firstLineIndent": mm(0)},
        {"id": "cover-spine", "name": "Lomo cubierta", "fontFamily": SANS, "fontSize": pt(8), "lineHeight": pt(10), "fontWeight": 600, "textAlign": "center", "color": col("white"), "letterSpacing": pt(1.2), "textTransform": "uppercase", "hyphenation": False, "firstLineIndent": mm(0)},
    ]

    return {
        "locale": "es",
        "symbolFont": "Guide Levels",
        "page": {
            "sizePreset": "21x28",
            "width": mm(PAGE_W),
            "height": mm(PAGE_H),
            "margins": {"top": mm(M_TOP), "bottom": mm(M_BOTTOM), "left": mm(M_INNER), "right": mm(M_OUTER), "mirror": True},
            "pageNumbering": {"format": "decimal", "startAt": 1},
        },
        "layout": {"layoutType": "double", "gutterWidth": mm(GUTTER)},
        "bodyText": {
            "fontFamily": TEXT,
            "fontSize": pt(9.5),
            "lineHeight": pt(15.6),
            "textAlign": "justify",
            "firstLineIndent": mm(4),
            "indentAfterHeading": False,
            "paragraphSpacing": False,
            "color": col("ink"),
            "boldColor": col("ink"),
            "italicColor": col("ink"),
            "referenceColor": col("band"),
            "referenceBold": True,
            "referenceItalic": False,
            "hyphenation": {"enabled": True, "locale": "es"},
            "avoidWidows": True,
            "avoidOrphans": True,
            "avoidRunts": True,
            "optimalLineBreaking": True,
        },
        "headings": {
            "fontFamily": DISPLAY,
            "color": col("ink"),
            "keepWithNext": True,
            "keepWithNextSplit": "fill",
            "snapToGrid": True,
            "snapTopToGrid": False,
            "balancing": {
                "enabled": True,
                "closingBox": "last",
                "maxLinesPerHeading": 2,
                "maxLinesBeforeLoose": 1,
                "stretchAfterLists": True,
                "maxLinesAfterList": 1,
                "stretchAfterDisplays": True,
                "stretchAfterFloats": True,
                "maxLinesAfterFloat": 1,
                "stretchAfterWideFloats": "flush",
                "looseParagraphs": True,
                "maxLooseParagraphs": 4,
                "trackParagraphs": True,
                "maxTracking": 24,
                "fillShortColumns": True,
                "shrinkListSpacing": True,
                "trailing": True,
                "trailingStep": "lines",
                "beforeSpan": True,
            },
            "levels": [
                {
                    "level": 1,
                    "fontSize": pt(28),
                    "lineHeight": pt(32),
                    "fontWeight": 700,
                    "span": "page",
                    "breakBefore": {"enabled": True, "parity": "always-odd"},
                    "numberingTemplate": "{1}",
                    "advancedDesign": chapter_opener(),
                    "dropCap": {
                        "lines": 3,
                        "fontFamily": DISPLAY,
                        "fontWeight": 700,
                        "color": col("band"),
                        "gap": em(0.22),
                        "leadIn": {"words": 3, "smallCaps": True},
                    },
                },
                {
                    "level": 2,
                    "fontFamily": HEAD,
                    "fontSize": pt(13.2),
                    "lineHeight": pt(15.6),
                    "fontWeight": 700,
                    "color": col("band"),
                    "numberingTemplate": "",
                    "marginTop": pt(15.6),
                    "marginBottom": pt(7.8),
                },
                {
                    "level": 3,
                    "fontFamily": HEAD,
                    "fontSize": pt(10),
                    "lineHeight": pt(15.6),
                    "fontWeight": 700,
                    "color": col("band"),
                    "numberingTemplate": "",
                    "marginTop": pt(15.6),
                    "marginBottom": pt(0),
                },
                {
                    "level": 4,
                    "fontFamily": HEAD,
                    "fontSize": pt(9.4),
                    "lineHeight": pt(13.6),
                    "fontWeight": 600,
                    "color": col("band"),
                    "numberingTemplate": "",
                    "marginTop": pt(9),
                    "marginBottom": pt(2),
                },
            ],
        },
        "headingStyles": [
            {
                "id": "cover",
                "name": "Cubierta",
                "numbered": False,
                "toc": False,
                "span": "page",
                "dropCap": False,
                "breakBefore": {"enabled": True, "parity": "odd"},
                "advancedDesign": cover_design(),
                "header": slot(),
                "footer": slot(),
                "layout": {"layoutType": "single"},
                "margins": {"top": mm(PAGE_H - 96), "bottom": mm(M_BOTTOM), "left": mm(M_INNER), "right": mm(PAGE_W - M_INNER - 110)},
            },
            contents_style,
            front_double_style,
            index_style,
            glossary_style,
            {
                "id": "back",
                "name": "Contraportada",
                "numbered": False,
                "toc": False,
                "span": "page",
                "dropCap": False,
                "breakBefore": {"enabled": True, "parity": "even"},
                "advancedDesign": back_cover_design(),
                "header": slot(),
                "footer": slot(),
                "layout": {"layoutType": "single"},
            },
        ],
        "paragraphStyles": [
            {"id": "standfirst", "name": "Entradilla", "fontFamily": TEXT, "fontSize": pt(11.4), "lineHeight": pt(16.2), "textAlign": "left", "firstLineIndent": mm(0), "spaceBetween": pt(6), "marginBottom": pt(6), "color": col("ink"), "boldColor": col("band"), "hyphenation": False},
            {"id": "signature", "name": "Firma", "fontFamily": SANS, "fontSize": pt(8), "lineHeight": pt(11.2), "textAlign": "right", "firstLineIndent": mm(0), "marginTop": pt(4), "color": col("muted")},
            *cover_styles,
        ],
        "calloutStyles": callout_styles(),
        "exerciseStyles": [
            {
                "id": "exercise",
                "name": "Ejercicio",
                "box": "exercise-card",
                "number": {"shape": "rounded", "background": col("band"), "color": col("white"), "fontFamily": SANS, "fontSize": em(0.92), "fontWeight": 700},
                "instruction": {"bold": True, "color": col("ink"), "fontFamily": SANS, "fontSize": pt(8.6)},
                "options": {"marker": "circle", "labels": "none", "indent": mm(0)},
                "blank": {"width": "longest", "extra": em(0.4), "color": col("band"), "weight": pt(0.7)},
                "match": {"look": "dots", "gap": em(3), "dotSize": em(0.42), "color": col("band")},
                "bank": {"box": "exercise-bank", "order": "alpha"},
                "grid": {"fontFamily": SANS},
                "level": {"glyph": "●", "empty": "○", "color": col("band")},
                "marginTop": pt(0),
                "marginBottom": pt(0),
                "itemSpacing": em(0.35),
            }
        ],
        "chipStyles": [
            {
                "id": "key", "name": "Tecla",
                "backgroundEnabled": True, "background": col("white"), "borderColor": col("muted"), "borderWidth": pt(0.6),
                "borderRadius": em(0.25), "paddingX": em(0.35), "fontFamily": SANS, "fontSize": em(0.85), "color": col("ink"),
            },
            {
                "id": "state", "name": "Estado",
                "backgroundEnabled": True, "background": col("tint"), "borderWidth": pt(0),
                "borderRadius": em(0.5), "paddingX": em(0.45), "fontFamily": SANS, "fontSize": em(0.85), "color": col("band"), "bold": True,
            },
        ],
        "markStyles": [
            {"id": "key", "name": "Resaltado", "background": {"hex": "#f3e4b2", "model": "hex"}, "borderRadius": em(0.15), "paddingX": em(0.12)}
        ],
        "pageTemplates": [sheet_template()],
        "parts": {
            "breakBefore": {"parity": "always-odd"},
            "breakAfter": {"enabled": True, "parity": "any"},
            "margins": {"top": mm(156), "bottom": mm(66), "left": mm(M_INNER), "right": mm(M_OUTER + 36)},
            "design": part_design(),
            "bodyStyle": {
                "fontFamily": TEXT, "fontSize": pt(11), "lineHeight": pt(16.5), "color": col("white"), "textAlign": "left",
                "numberColor": col("white"), "bulletColor": col("white"),
                "orderedLists": {"numberFormat": "arabic", "separator": "", "gap": mm(3), "indent": mm(0), "fontFamily": SANS, "numberFontSize": pt(9), "itemSpacing": pt(3)},
            },
        },
        "toc": {
            "levels": [
                {
                    "level": 1, "fontFamily": DISPLAY, "fontSize": pt(10.2), "lineHeight": pt(12.2), "fontWeight": 600, "color": col("ink"),
                    "numberWidth": mm(9), "numberGap": mm(2), "numberFontFamily": SANS, "numberFontSize": pt(8.2), "numberColor": col("band"), "marginTop": pt(2.0),
                }
            ],
            "unnumbered": {"fontFamily": TEXT, "fontWeight": 400, "italic": True, "color": col("ink")},
            "pageNumber": {"fontFamily": SANS, "fontSize": pt(8.5), "fontWeight": 700, "color": col("ink"), "width": mm(9)},
            "leader": {"enabled": True, "char": ".", "gap": mm(1.5)},
            "groups": {"keepTogether": True},
            "subtitle": {"enabled": True, "attr": "summary", "fontFamily": TEXT, "fontSize": pt(7.2), "italic": True, "color": col("muted"), "indent": mm(11)},
            "parts": {
                "enabled": True,
                "height": pt(13.2),
                "marginTop": pt(6.5),
                "marginBottom": pt(1.0),
                "design": slot(
                    box_el("tocPartBand", "band", at("container", "left"), width=6.5, height=6.5),
                    text_el("tocPart", "Parte {number} · {titleText}", at("#tocPartBand", "right-of"), offset=(2.8, 0), width=150, size=8.0, weight=700, color="band", upper=True, tracking=1.8),
                ),
            },
        },
        "links": {
            "print": "notes",
            "show": "both",
            "urlDisplay": "short",
            "visibleUrls": "note",
            "repeat": "first",
            "qr": {"size": mm(11), "side": "end"},
            "style": {"color": col("band"), "underline": "solid"},
        },
        "htmlViewer": {"overrides": {"parts": {"page": False}, "links": {"print": "none"}}},
        "canvasViewer": {"pageGap": 0},
        "folio": {
            "tilt": 44,
            "yaw": -14,
            "paper": {"type": "coatedGloss", "grammage": 170},
            "binding": {"cover": "pages"},
            "surface": {"type": "felt", "color": {"hex": "#3a4a86", "model": "hex"}},
            "lighting": {"environment": "studio"},
        },
        "production": {
            "versions": [
                {"id": "paperback", "name": "Rústica", "binding": "perfect", "spineText": {"minSpine": 5}},
                {"id": "hardcover", "name": "Cartoné", "binding": "case-flat"},
            ]
        },
        "cover": {
            "background": {"hex": COLOURS["night"], "model": "hex"},
            "verticalAlign": {"front": "bottom", "back": "middle"},
            "elements": [
                {"id": "art", "kind": "image", "zone": "front", "x": 0, "y": -3, "width": PAGE_W + 3, "height": 153, "resourceId": "guide-cover", "fit": "cover"},
                *[
                    {"id": f"band-{k}", "kind": "box", "zone": "back", "x": M_OUTER + k * 14, "y": 30, "width": 12, "height": 2.5, "color": {"hex": COLOURS[cid], "model": "hex"}}
                    for k, cid in enumerate(["main-color", "gilt", "teal", "vermilion", "indigo"])
                ],
            ],
            "finishes": [{"id": "art-varnish", "process": "varnish", "sheen": "gloss", "shape": {"element": "art"}}],
        },
        "header": running_heads(),
        "footer": opener_footer(),
        "captionStyle": {
            "fontFamily": SANS, "fontSize": pt(7.5), "color": col("ink"), "align": "left", "gap": mm(2),
            "labelBold": True, "labelColor": col("band"), "descriptionItalic": False,
            "note": {"fontSize": pt(6.5), "color": col("muted"), "italic": False, "gap": mm(0.6)},
        },
        "tableStyle": {
            "bodyFontFamily": SANS, "bodyFontSize": pt(7.9), "bodyColor": col("ink"),
            "headerFontFamily": SANS, "headerFontSize": pt(7.7), "headerBold": True, "headerColor": col("white"),
            "headerBackgroundEnabled": True, "headerBackground": col("ink"),
            "borderColor": col("rule"), "borderWidth": pt(0.5), "cellPadding": mm(1.3), "rules": "horizontal",
        },
        "codeStyle": {
            "fontFamily": CODE,
            "fontSize": pt(7.4),
            "background": col("panel"),
            "borderRadius": mm(1.4),
            "padding": {"top": mm(2.6), "right": mm(3), "bottom": mm(2.6), "left": mm(3)},
            "lineNumberColor": {"hex": "#5c6168", "model": "hex"},
            "highlightBackground": {"hex": "#e2e6f0", "model": "hex"},
            "tokens": {
                "string": {"color": {"hex": "#2f6a20", "model": "hex"}},
                "number": {"color": {"hex": "#82510a", "model": "hex"}},
                "meta": {"color": {"hex": "#82510a", "model": "hex"}},
                "comment": {"color": {"hex": "#5c6168", "model": "hex"}, "italic": True},
            },
            "titleStyle": {"fontFamily": CODE, "fontSize": pt(7.2), "fontWeight": 600, "color": col("band")},
            "inline": {
                "fontSize": pt(7.6),
                "color": col("ink"),
                "background": {"hex": "#eceae4", "model": "hex"},
                "borderColor": {"hex": "#d3d0c7", "model": "hex"},
                "borderWidth": pt(0.3),
                "borderRadius": em(0.25),
                "paddingX": em(0.25),
                "paddingY": em(0.1),
            },
        },
        "unorderedLists": {"bulletChar": "•", "color": col("band"), "marginTop": pt(15.6), "marginBottom": pt(15.6)},
        "orderedLists": {"color": col("band"), "marginTop": pt(15.6), "marginBottom": pt(15.6)},
        "index": {
            "fontFamily": SANS,
            "fontSize": pt(9.6),
            "lineHeight": pt(15.6),
            "entrySpacing": pt(5.6),
            "groups": {"marginTop": pt(15.6), "splitMinEntries": 1},
        },
        "colorPalette": palette_entries,
        "checks": {"contentInConfig": {"allow": ["Guía de Postext", "postext.dev · github.com/drnachio/postext"]}},
        "resourceTypes": [
            {"id": "figure", "name": "Figura", "namePlural": "Figuras", "shortLabel": "Fig.", "captionPrefix": "Figura", "numberingTemplate": "{h1}.{n}", "resetOn": "h1"},
            {"id": "table", "name": "Tabla", "namePlural": "Tablas", "shortLabel": "Tabla", "captionPrefix": "Tabla", "numberingTemplate": "{h1}.{n}", "resetOn": "h1"},
            {"id": "video", "name": "Vídeo", "namePlural": "Vídeos", "shortLabel": "Vídeo", "captionPrefix": "Vídeo", "numberingTemplate": "{h1}.{n}", "resetOn": "h1"},
        ],
        "pdfGeneration": {"outlines": True},
    }


def extract_es_template():
    cfg = build_config()
    resources = build_resources()
    tpl = {
        "name": "Guía de Postext (Edición alternativa)",
        "description": "Propuesta alternativa en español de la Guía de Postext: redacción más clara y didáctica, nuevas ilustraciones vectoriales y maquetación equilibrada por pliegos sin huecos.",
        "wording": {
            "book": "Guía de Postext",
            "kicker": "Capítulo {chapterNumber} · {partTitle}",
            "partLabel": "Parte",
            "tocPart": "Parte {number} · {titleText}",
        },
        "headingStyleNames": {hs["id"]: hs["name"] for hs in cfg["headingStyles"]},
        "callouts": {
            cs["id"]: {k: cs[k] for k in ("name", "title") if k in cs}
            for cs in cfg["calloutStyles"]
        },
        "production": {pv["id"]: pv["name"] for pv in cfg["production"]["versions"]},
        "paletteNames": {p["id"]: p["name"] for p in cfg["colorPalette"]},
        "resourceTypes": {
            rt["id"]: {k: rt[k] for k in ("name", "namePlural", "shortLabel", "captionPrefix")}
            for rt in cfg["resourceTypes"]
        },
        "captions": {
            r["id"]: {k: r[k] for k in ("caption", "altText") if k in r}
            for r in resources
            if r["kind"] != "table"
        },
        "tables": {
            r["id"]: {
                "caption": r["caption"],
                "headers": [c["content"] for c in r["table"]["model"]["rows"][0]],
                "rows": [[c["content"] for c in row] for row in r["table"]["model"]["rows"][1:]],
            }
            for r in resources
            if r["kind"] == "table"
        },
    }
    I18N_DIR.mkdir(parents=True, exist_ok=True)
    out = I18N_DIR / "locale_es_template.json"
    out.write_text(json.dumps(tpl, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out} ({out.stat().st_size:,} bytes)")


def available_locales():
    present = []
    for loc in LOCALE_ORDER:
        if loc == "es":
            present.append("es")
        elif (CHAPTERS_ROOT / loc).is_dir() and (I18N_DIR / f"locale_{loc}.json").exists():
            if list((CHAPTERS_ROOT / loc).glob("*.md")):
                present.append(loc)
    return present


def apply_resource_overrides(base_resources: list[dict], overrides: list[dict]) -> list[dict]:
    by_id = {ov["id"]: ov for ov in overrides}
    out = []
    for r in base_resources:
        rc = copy.deepcopy(r)
        if rc["id"] in by_id:
            for k, v in by_id[rc["id"]].items():
                if k != "id":
                    rc[k] = v
        out.append(rc)
    return out


def _is_atom(v) -> bool:
    return isinstance(v, dict) and ("hex" in v or ("value" in v and "unit" in v))


def _entry_key_of(key: str, general: list, own: list) -> str | None:
    candidates = ["level"] if key == "levels" else (["name"] if key == "customFonts" else ["id"])
    combined = general + own
    if not combined:
        return None
    for field in candidates:
        if all(isinstance(e, dict) and isinstance(e.get(field), (str, int)) for e in combined):
            return field
    return None


def _keeps_order(general: list, own: list, field: str) -> bool:
    g_keys = [e[field] for e in general]
    o_keys = [e[field] for e in own]
    if len(set(g_keys)) != len(g_keys) or len(set(o_keys)) != len(o_keys):
        return False
    g_set = set(g_keys)
    kept = [k for k in o_keys if k in g_set]
    g_kept = [k for k in g_keys if k in set(o_keys)]
    return kept == g_kept and o_keys[: len(kept)] == kept


def make_config_override(general, own, key_name: str = ""):
    """Exact port of Postext's diffConfigLayers / diffValue (configLayers.js)."""
    if general == own:
        return None if own is None else "__SAME__"
    if own is None:
        return None
    if isinstance(own, list) and isinstance(general, list):
        field = _entry_key_of(key_name, general, own)
        if field and _keeps_order(general, own, field):
            out = []
            g_map = {g[field]: g for g in general}
            for entry in own:
                kv = entry[field]
                if kv not in g_map:
                    out.append(entry)
                else:
                    d = make_config_override(g_map[kv], entry, "")
                    if d != "__SAME__":
                        out.append({**d, field: kv})
            o_keys = {e[field] for e in own}
            for g in general:
                if g[field] not in o_keys:
                    out.append({field: g[field], "$remove": True})
            return out if out else "__SAME__"
        if field:
            return [{field: g[field], "$remove": True} for g in general] + list(own)
        return own
    if isinstance(own, dict) and isinstance(general, dict) and not _is_atom(own) and not _is_atom(general):
        out = {}
        for k in list(dict.fromkeys([*general.keys(), *own.keys()])):
            if k not in own:
                out[k] = None
            elif k not in general:
                out[k] = own[k]
            else:
                d = make_config_override(general[k], own[k], k)
                if d != "__SAME__":
                    out[k] = d
        return out if out else "__SAME__"
    return own


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--extract-template", action="store_true")
    ap.add_argument("--standalone", default=None, help="Build standalone preset.json for one locale")
    ap.add_argument("--out", default=None, help="Output preset.json path (used with --standalone)")
    args = ap.parse_args()

    if args.extract_template:
        extract_es_template()
        return

    base_cfg = build_config()
    base_res = build_resources()
    fonts = build_fonts()

    if args.standalone:
        loc = args.standalone
        if loc == "es":
            cfg = base_cfg
            res = base_res
            name = "Guía de Postext (Edición alternativa)"
            desc = "Propuesta alternativa en español de la Guía de Postext."
            cover_md = "cover.md"
        else:
            loc_data = json.loads((I18N_DIR / f"locale_{loc}.json").read_text(encoding="utf-8"))
            cfg = build_locale_config(base_cfg, loc, loc_data)
            svg_dir = RESOURCES_DIR / loc
            svg_ids = {p.stem for p in svg_dir.glob("*.svg")} if svg_dir.is_dir() else set()
            ovs = build_locale_resource_overrides(base_res, loc, loc_data, svg_ids)
            res = apply_resource_overrides(base_res, ovs)
            name = loc_data["name"]
            desc = loc_data["description"]
            cover_md = f"cover.{loc}.md" if (ROOT / f"cover.{loc}.md").exists() else "cover.md"
        manifest = {
            "version": 2,
            "configVersion": 22,
            "id": f"postext-guide-v2-{loc}",
            "name": name,
            "description": desc,
            "locale": loc,
            "locales": [loc],
            "license": "MIT",
            "credits": "Postext · SIL Open Font License, Guide Levels (MIT)",
            "coverMarkdown": cover_md,
            "view": {"canvasScope": "book"},
            "chapters": {loc: discover_chapters(loc)},
            "config": cfg,
            "resources": res,
            "fonts": fonts,
        }
        out = Path(args.out) if args.out else (ROOT / f"preset.{loc}.json")
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote standalone [{loc}] {out} ({out.stat().st_size:,} bytes) · {len(manifest['chapters'][loc])} chapters")
        return

    locs = available_locales()
    chapters_map = {loc: discover_chapters(loc) for loc in locs}

    # Build English as the canonical default base locale of `postext-guide.postext`,
    # with all other 11 editions (including Spanish) stored cleanly in `localized[loc]`.
    primary = "en" if "en" in locs else "es"
    if primary == "en":
        en_data = json.loads((I18N_DIR / "locale_en.json").read_text(encoding="utf-8"))
        primary_cfg = build_locale_config(base_cfg, "en", en_data)
        en_svg_ids = {p.stem for p in (RESOURCES_DIR / "en").glob("*.svg")}
        primary_res = apply_resource_overrides(
            base_res,
            build_locale_resource_overrides(base_res, "en", en_data, en_svg_ids),
        )
        primary_name = en_data["name"]
        primary_desc = en_data["description"]
        primary_cover = "cover.en.md"
    else:
        primary_cfg = base_cfg
        es_svg_ids = {p.stem for p in (RESOURCES_DIR / "es").glob("*.svg")}
        primary_res = apply_resource_overrides(
            base_res,
            [{"id": sid, "file": f"resources/es/{sid}.svg"} for sid in sorted(es_svg_ids)],
        )
        primary_name = "Guía de Postext"
        primary_desc = "La guía oficial de Postext."
        primary_cover = "cover.es.md"

    localized = {}
    for loc in locs:
        if loc == primary:
            continue
        loc_data = json.loads((I18N_DIR / f"locale_{loc}.json").read_text(encoding="utf-8"))
        loc_cfg = base_cfg if loc == "es" else build_locale_config(base_cfg, loc, loc_data)
        loc_cfg_diff = make_config_override(primary_cfg, loc_cfg)
        svg_dir = RESOURCES_DIR / loc
        svg_ids = {p.stem for p in svg_dir.glob("*.svg")} if svg_dir.is_dir() else set()
        ovs = build_locale_resource_overrides(base_res, loc, loc_data, svg_ids)
        entry = {
            "name": loc_data["name"],
            "description": loc_data["description"],
            "config": loc_cfg_diff,
            "resources": ovs,
        }
        if (ROOT / f"cover.{loc}.md").exists():
            entry["coverMarkdown"] = f"cover.{loc}.md"
        localized[loc] = entry

    manifest = {
        "version": 2,
        "configVersion": 22,
        "id": "postext-guide",
        "name": primary_name,
        "description": primary_desc,
        "locale": primary,
        "locales": locs,
        "license": "MIT",
        "credits": "Postext · Fraunces, Lora, Geist, Geist Mono & Bricolage Grotesque (SIL Open Font License), Guide Levels (MIT)",
        "coverMarkdown": primary_cover,
        "view": {"canvasScope": "book"},
        "chapters": chapters_map,
        "config": primary_cfg,
        "resources": primary_res,
        "fonts": fonts,
    }
    if localized:
        manifest["localized"] = localized

    out = ROOT / "preset.json"
    out.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out} ({out.stat().st_size:,} bytes) · primary={primary} · {len(locs)} locales ({', '.join(locs)}) · {len(primary_res)} resources")


if __name__ == "__main__":
    main()
