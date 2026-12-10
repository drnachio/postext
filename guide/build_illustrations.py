#!/usr/bin/env python3
"""Generate bespoke, publication-grade vector SVG illustrations for the
alternative Spanish Postext Guide (drafts/postext-guide-v2).

Design contract:
- Pure SVG vector primitives (no filters/dropShadows that force PDF rasterization).
- Unified scale: 4 SVG units = 1 mm (680 units = 170 mm full page width;
  324 units = 81 mm single column width), so typography stays optically identical
  across every figure in the book.
- Uses Postext corporate palette and bundled fonts (Geist, Geist Mono, Fraunces, Lora).
"""

from pathlib import Path
from xml.sax.saxutils import escape
import argparse
import json
import re

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "resources"
OUT.mkdir(parents=True, exist_ok=True)
I18N_DIR = ROOT / "i18n"
I18N_DIR.mkdir(parents=True, exist_ok=True)

_ACTIVE_MAP: dict[str, str] = {}
_ACTIVE_LOCALE: str = "es"
_RECORDED: list[str] = []
_RECORDING: bool = False


def tr(s: str) -> str:
    if _RECORDING:
        if s and re.search(r"[A-Za-zÁÉÍÓÚÜÑáéíóúüñ]", s) and s not in _RECORDED:
            _RECORDED.append(s)
        return s
    return _ACTIVE_MAP.get(s, s)


def map_family(family: str) -> str:
    if _ACTIVE_LOCALE in ("el", "ru"):
        if family == F_SANS:
            return "Inter, -apple-system, 'Helvetica Neue', Arial, sans-serif"
        if family == F_MONO:
            return "'JetBrains Mono', ui-monospace, monospace"
        if family == F_SERIF:
            return "Literata, Georgia, serif"
        if family == F_DISP:
            return "'Noto Serif Display', Georgia, serif"
    elif _ACTIVE_LOCALE == "ar":
        if family == F_MONO:
            return "'Geist Mono', 'IBM Plex Sans Arabic', monospace"
        if family == F_SERIF:
            return "Amiri, 'IBM Plex Sans Arabic', serif"
        if family == F_DISP:
            return "'Noto Kufi Arabic', 'IBM Plex Sans Arabic', sans-serif"
        return "'IBM Plex Sans Arabic', Arial, sans-serif"
    elif _ACTIVE_LOCALE == "zh-Hans":
        if family == F_MONO:
            return "'Geist Mono', 'Noto Sans SC', monospace"
        if family in (F_SERIF, F_DISP):
            return "'Noto Serif SC', serif"
        return "'Noto Sans SC', sans-serif"
    elif _ACTIVE_LOCALE == "ja":
        if family == F_MONO:
            return "'Geist Mono', 'Noto Sans JP', monospace"
        if family in (F_SERIF, F_DISP):
            return "'Noto Serif JP', serif"
        return "'Noto Sans JP', sans-serif"
    return family

# Postext corporate palette
C = {
    "ink": "#15171c",
    "night": "#0e1014",
    "white": "#ffffff",
    "blue": "#2b4acb",
    "blue_dark": "#1d2f8c",
    "blue_soft": "#edf1fc",
    "blue_mid": "#b9c7f2",
    "gold": "#8f6408",
    "gilt": "#d8a21b",
    "gold_soft": "#faf4e4",
    "gold_mid": "#e8cf91",
    "teal": "#1f7a6d",
    "teal_soft": "#e8f5f2",
    "teal_mid": "#9fd3c9",
    "vermilion": "#c0452f",
    "vermilion_soft": "#fceee9",
    "vermilion_mid": "#ebb5aa",
    "indigo": "#4a3b7c",
    "indigo_soft": "#f1eef9",
    "indigo_mid": "#c4b8e6",
    "panel": "#f3f5fa",
    "panel_warm": "#faf7f0",
    "rule": "#dad5cb",
    "rule_strong": "#b9b4a8",
    "muted": "#5a5f6b",
    "mist": "#9aa0ad",
    "line_grey": "#cdd4e0",
    "line_dark": "#7f899b",
}

F_SANS = "Geist, -apple-system, 'Helvetica Neue', Arial, sans-serif"
F_MONO = "'Geist Mono', ui-monospace, SFMono-Regular, Menlo, monospace"
F_SERIF = "Lora, Georgia, serif"
F_DISP = "Fraunces, Georgia, serif"


def svg_wrap(w: int, h: int, label: str, body: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" '
        f'width="{w}" height="{h}" role="img" aria-label="{escape(tr(label))}">\n'
        f"{body}\n</svg>\n"
    )


def rect(x, y, w, h, fill="none", stroke="none", sw=1, rx=0, dash="", opacity=None):
    attrs = [f'x="{x}"', f'y="{y}"', f'width="{w}"', f'height="{h}"']
    if rx:
        attrs.append(f'rx="{rx}"')
    attrs.append(f'fill="{fill}"')
    if stroke != "none":
        attrs.append(f'stroke="{stroke}" stroke-width="{sw}"')
    if dash:
        attrs.append(f'stroke-dasharray="{dash}"')
    if opacity is not None:
        attrs.append(f'opacity="{opacity}"')
    return f"  <rect {' '.join(attrs)}/>"


def line(x1, y1, x2, y2, stroke=C["rule_strong"], sw=1, dash=""):
    d = f' stroke-dasharray="{dash}"' if dash else ""
    return f'  <line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{stroke}" stroke-width="{sw}"{d}/>'


def text(x, y, s, size=10.5, fill=C["ink"], weight=400, family=F_SANS, anchor="start", italic=False, tracking=None):
    txt = tr(s)
    fam = map_family(family)
    if _ACTIVE_LOCALE == "ar":
        italic = False
        tracking = None
    elif _ACTIVE_LOCALE in ("zh-Hans", "ja"):
        italic = False
    style = ' font-style="italic"' if italic else ""
    ls = f' letter-spacing="{tracking}"' if tracking else ""
    return (
        f'  <text x="{x}" y="{y}" font-family="{fam}" font-size="{size}" '
        f'font-weight="{weight}" fill="{fill}" text-anchor="{anchor}"{style}{ls}>{escape(txt)}</text>'
    )


def pill(x, y, w, h, label, bg, fg, stroke="none", size=9.5, weight=700, family=F_SANS):
    r = h / 2
    out = [rect(x, y, w, h, fill=bg, stroke=stroke, sw=1 if stroke != "none" else 0, rx=r)]
    out.append(text(x + w / 2, y + h / 2 + size * 0.35, label, size=size, fill=fg, weight=weight, family=family, anchor="middle"))
    return "\n".join(out)


def arrow_h(x1, y, x2, color=C["blue"], sw=1.6):
    dx = 6 if x2 > x1 else -6
    pts = f"{x2},{y} {x2-dx},{y-3.5} {x2-dx},{y+3.5}"
    return "\n".join([
        f'  <line x1="{x1}" y1="{y}" x2="{x2-dx*0.6}" y2="{y}" stroke="{color}" stroke-width="{sw}" stroke-linecap="round"/>',
        f'  <polygon points="{pts}" fill="{color}"/>',
    ])


def arrow_v(x, y1, y2, color=C["blue"], sw=1.6):
    dy = 6 if y2 > y1 else -6
    pts = f"{x},{y2} {x-3.5},{y2-dy} {x+3.5},{y2-dy}"
    return "\n".join([
        f'  <line x1="{x}" y1="{y1}" x2="{x}" y2="{y2-dy*0.6}" stroke="{color}" stroke-width="{sw}" stroke-linecap="round"/>',
        f'  <polygon points="{pts}" fill="{color}"/>',
    ])


def text_lines(x, y, w, count, pitch=7, h=2.8, fill=C["line_grey"], last_frac=0.62, indent=0):
    out = []
    for i in range(count):
        lx = x + (indent if i == 0 else 0)
        lw = (w - (indent if i == 0 else 0)) * (last_frac if i == count - 1 else 1.0)
        out.append(rect(lx, y + i * pitch, round(lw, 1), h, fill=fill, rx=1.4))
    return "\n".join(out)


# ---------------------------------------------------------------------------
# 1. Web UI Layout vs Editorial Layout (Cap. 1, 680 x 240)
# ---------------------------------------------------------------------------
def build_web_vs_editorial():
    p = []
    # Left panel: Application / Web scroll
    p.append(rect(6, 6, 312, 228, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(pill(20, 18, 128, 20, "MAQUETACIÓN DE INTERFAZ", C["white"], C["muted"], C["rule_strong"], size=8.2))
    p.append(text(158, 31.5, "CSS · Flujo continuo", size=9.5, fill=C["muted"], weight=600))

    # Browser window
    p.append(rect(28, 48, 268, 152, fill=C["white"], stroke=C["rule_strong"], sw=1.1, rx=5))
    p.append(rect(28, 48, 268, 18, fill="#e9edf5", stroke=C["rule_strong"], sw=1, rx=5))
    p.append(rect(28, 60, 268, 6, fill="#e9edf5"))
    for i, col in enumerate(["#d68d82", "#e3c57c", "#85b8a7"]):
        p.append(f'  <circle cx="{40 + i*10}" cy="57" r="2.6" fill="{col}"/>')
    p.append(rect(76, 53, 140, 8, fill=C["white"], rx=4))
    # Scrollbar
    p.append(rect(286, 70, 5, 124, fill="#edf0f6", rx=2.5))
    p.append(rect(286, 74, 5, 36, fill="#a8b2c4", rx=2.5))
    # Responsive cards / infinite content
    p.append(rect(40, 74, 236, 16, fill=C["blue_soft"], rx=3))
    p.append(rect(48, 79, 95, 5, fill=C["blue"], rx=2))
    p.append(rect(228, 78, 40, 8, fill=C["blue"], rx=4))
    p.append(rect(40, 98, 112, 42, fill=C["panel"], stroke=C["rule"], sw=0.8, rx=3))
    p.append(text_lines(48, 106, 96, 4, pitch=7, fill=C["line_grey"]))
    p.append(rect(162, 98, 114, 42, fill=C["panel"], stroke=C["rule"], sw=0.8, rx=3))
    p.append(text_lines(170, 106, 98, 4, pitch=7, fill=C["line_grey"]))
    # Bottom faded overflow lines
    p.append(text_lines(40, 150, 236, 5, pitch=7.5, fill="#d7dce6", last_frac=0.85))
    p.append(rect(29, 182, 254, 17, fill=C["white"], opacity=0.72))
    p.append(text(162, 194, "↓ desplazamiento sin fin, sin páginas ni folios", size=8.5, fill=C["muted"], italic=True, anchor="middle"))

    # Bottom bullets left
    p.append(text(28, 220, "Ideal para pantallas interactivas, paneles y aplicaciones", size=9.2, fill=C["muted"], weight=500))

    # Divider arrow
    p.append(arrow_h(324, 120, 356, color=C["blue"], sw=2))

    # Right panel: Postext Editorial Spread
    p.append(rect(362, 6, 312, 228, fill=C["blue_soft"], stroke=C["blue_mid"], sw=1.2, rx=8))
    p.append(pill(376, 18, 140, 20, "MAQUETACIÓN EDITORIAL", C["blue"], C["white"], size=8.2))
    p.append(text(526, 31.5, "Postext · Páginas fijas", size=9.5, fill=C["blue_dark"], weight=700))

    # Facing spread (two pages)
    p.append(rect(380, 48, 136, 152, fill=C["white"], stroke=C["blue_mid"], sw=1.1, rx=2))
    p.append(rect(516, 48, 136, 152, fill=C["white"], stroke=C["blue_mid"], sw=1.1, rx=2))
    p.append(line(516, 48, 516, 200, stroke=C["rule_strong"], sw=1.2))
    # Baseline grid faint lines across spread
    for gy in range(72, 192, 8):
        p.append(line(388, gy, 508, gy, stroke="#eef1fa", sw=0.7))
        p.append(line(524, gy, 644, gy, stroke="#eef1fa", sw=0.7))
    # Running heads
    p.append(text(388, 60, "14", size=7, fill=C["blue"], weight=700))
    p.append(text(400, 60, "GUÍA DE POSTEXT", size=6.2, fill=C["muted"], tracking=0.8))
    p.append(line(388, 63, 508, 63, stroke=C["rule"], sw=0.6))
    p.append(text(636, 60, "15", size=7, fill=C["blue"], weight=700, anchor="end"))
    p.append(text(624, 60, "FUNDAMENTOS", size=6.2, fill=C["muted"], tracking=0.8, anchor="end"))
    p.append(line(524, 63, 644, 63, stroke=C["rule"], sw=0.6))
    # Verso two balanced columns
    p.append(text_lines(388, 70, 56, 7, pitch=8, fill=C["line_dark"], last_frac=0.65))
    p.append(text_lines(388, 134, 56, 7, pitch=8, fill=C["line_dark"], indent=7, last_frac=0.8))
    p.append(text_lines(452, 70, 56, 8, pitch=8, fill=C["line_dark"], last_frac=0.55))
    p.append(rect(452, 140, 56, 46, fill=C["gold_soft"], stroke=C["gilt"], sw=0.9, rx=2))
    p.append(rect(452, 140, 3, 46, fill=C["gilt"]))
    p.append(text_lines(459, 148, 44, 4, pitch=7.5, fill=C["gold"], last_frac=0.75))
    # Recto floated figure + two balanced columns
    p.append(rect(524, 70, 120, 44, fill=C["blue_soft"], stroke=C["blue"], sw=0.9, rx=2))
    p.append(text(584, 95, "Figura 1.1 · Flotante", size=7.8, fill=C["blue_dark"], weight=700, anchor="middle"))
    p.append(text_lines(524, 122, 56, 8, pitch=8, fill=C["line_dark"], last_frac=0.72))
    p.append(text_lines(588, 122, 56, 8, pitch=8, fill=C["line_dark"], indent=7, last_frac=0.85))
    # Baseline alignment tick marks across gutter
    p.append(line(508, 186, 524, 186, stroke=C["gilt"], sw=1.2, dash="2 2"))
    p.append(text(516, 220, "Rejilla compartida, columnas a la par, flotantes y PDF/EPUB", size=9.2, fill=C["blue_dark"], weight=600, anchor="middle"))

    return svg_wrap(680, 240, "Comparación entre maquetación de interfaz web en CSS y maquetación editorial en Postext", "\n".join(p))


# ---------------------------------------------------------------------------
# 2. Pipeline Architecture (Cap. 2, 680 x 232)
# ---------------------------------------------------------------------------
def build_pipeline_architecture():
    p = []
    p.append(rect(4, 4, 672, 224, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))

    # Column 1: Inputs
    p.append(text(66, 26, "1. ENTRADAS", size=8.5, fill=C["muted"], weight=700, anchor="middle", tracking=1.2))
    inputs = [
        ("Markdown", "Capítulos y estructura", C["white"], C["blue"]),
        ("Configuración", "Tipografía, grid y reglas", C["white"], C["gold"]),
        ("Recursos", "Figuras, tablas y fuentes", C["white"], C["teal"]),
    ]
    for i, (t, sub, bg, acc) in enumerate(inputs):
        y = 38 + i * 56
        p.append(rect(16, y, 104, 44, fill=bg, stroke=C["rule_strong"], sw=1, rx=5))
        p.append(rect(16, y, 4, 44, fill=acc, rx=1))
        p.append(text(28, y + 18, t, size=10, fill=C["ink"], weight=700))
        p.append(text(28, y + 32, sub, size=8, fill=C["muted"]))
        p.append(arrow_h(122, y + 22, 146, color=C["muted"], sw=1.3))

    # Column 2: Engine core box
    p.append(rect(148, 22, 294, 192, fill=C["white"], stroke=C["blue"], sw=1.4, rx=8))
    p.append(rect(148, 22, 294, 24, fill=C["blue"], rx=7))
    p.append(rect(148, 38, 294, 8, fill=C["blue"]))
    p.append(text(295, 38, "MOTOR DE MAQUETACIÓN POSTEXT", size=8.8, fill=C["white"], weight=700, anchor="middle", tracking=1.1))

    stages = [
        ("Análisis (AST)", "Lee bloques, directivas, referencias e índice"),
        ("Medición sin DOM", "Métricas de canvas + caché (300–600×)"),
        ("Corte óptimo WASM", "Algoritmo Knuth–Plass por párrafo entero"),
        ("7 pasadas + bucle", "Columnas, flotantes, notas y convergencia"),
    ]
    for i, (st, desc) in enumerate(stages):
        y = 54 + i * 38
        fill = C["blue_soft"] if i == 3 else C["panel"]
        stroke = C["blue"] if i == 3 else C["rule"]
        p.append(rect(162, y, 224, 30, fill=fill, stroke=stroke, sw=1, rx=5))
        p.append(text(172, y + 13, st, size=9.5, fill=C["blue_dark"] if i == 3 else C["ink"], weight=700))
        p.append(text(172, y + 24.5, desc, size=7.8, fill=C["muted"]))
        if i < 3:
            p.append(arrow_v(274, y + 30, y + 38, color=C["blue_mid"], sw=1.3))

    # Convergence loop arc on right inside engine box
    p.append('  <path d="M 388 182 C 424 182 424 128 388 128" fill="none" stroke="#d8a21b" stroke-width="2" stroke-linecap="round"/>')
    p.append('  <polygon points="386,128 394,124 394,132" fill="#d8a21b"/>')
    p.append(text(412, 152, "≤ 5", size=9.5, fill=C["gold"], weight=700, anchor="middle"))
    p.append(text(412, 163, "vueltas", size=7.5, fill=C["gold"], anchor="middle"))

    # Arrow to VDT
    p.append(arrow_h(444, 118, 468, color=C["blue"], sw=1.8))

    # Column 3: VDT
    p.append(rect(470, 62, 66, 112, fill=C["ink"], stroke=C["ink"], sw=1, rx=7))
    p.append(text(503, 98, "VDT", size=14, fill=C["gilt"], weight=700, anchor="middle", family=F_DISP))
    p.append(text(503, 116, "Árbol", size=8.5, fill=C["white"], anchor="middle"))
    p.append(text(503, 128, "virtual", size=8.5, fill=C["white"], anchor="middle"))
    p.append(text(503, 144, "x, y reales", size=7.5, fill=C["mist"], anchor="middle", family=F_MONO))
    p.append(text(503, 156, "en pt / mm", size=7.5, fill=C["mist"], anchor="middle", family=F_MONO))

    # Column 4: Outputs
    p.append(text(612, 26, "4 SALIDAS", size=8.5, fill=C["muted"], weight=700, anchor="middle", tracking=1.2))
    outputs = [
        ("Canvas", "Vista previa viva y Folio 3D", C["blue"]),
        ("HTML", "Lectura web e interactividad", C["teal"]),
        ("PDF / PDF-X", "Imprenta y PDF/UA accesible", C["gold"]),
        ("EPUB 3", "Maquetación fija y fluida", C["vermilion"]),
    ]
    for i, (o, sub, acc) in enumerate(outputs):
        y = 38 + i * 44
        p.append(arrow_h(538, 118 if i in (1, 2) else (88 if i == 0 else 148), 558, color=C["muted"], sw=1.2))
        p.append(rect(560, y, 106, 36, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=5))
        p.append(f'  <circle cx="572" cy="{y+14}" r="3.5" fill="{acc}"/>')
        p.append(text(581, y + 17, o, size=9.2, fill=C["ink"], weight=700))
        p.append(text(570, y + 29, sub, size=7.3, fill=C["muted"]))

    return svg_wrap(680, 232, "Arquitectura del motor de Postext desde el Markdown hasta Canvas, HTML, PDF y EPUB", "\n".join(p))


# ---------------------------------------------------------------------------
# 3. Measurement Speed (Cap. 2, 324 x 165)
# ---------------------------------------------------------------------------
def build_measurement_speed():
    p = []
    p.append(rect(4, 4, 316, 157, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(18, 26, "TIEMPO DE MEDICIÓN (1000 PALABRAS)", size=8.5, fill=C["muted"], weight=700, tracking=1))

    # Bar 1: DOM
    p.append(text(18, 52, "Midendo en el DOM (reflow)", size=9.5, fill=C["ink"], weight=600))
    p.append(rect(18, 60, 266, 22, fill="#e4e8f0", stroke=C["rule_strong"], sw=0.8, rx=4))
    p.append(rect(18, 60, 266, 22, fill=C["vermilion_soft"], stroke=C["vermilion"], sw=1, rx=4))
    p.append(text(276, 74.5, "~180–350 ms", size=9, fill=C["vermilion"], weight=700, anchor="end", family=F_MONO))

    # Bar 2: Postext Canvas metrics
    p.append(text(18, 104, "Postext (Canvas + caché aritmética)", size=9.5, fill=C["blue_dark"], weight=700))
    p.append(rect(18, 112, 266, 22, fill=C["white"], stroke=C["rule"], sw=0.8, rx=4))
    p.append(rect(18, 112, 16, 22, fill=C["blue"], rx=4))
    p.append(text(42, 126.5, "< 0,6 ms  ·  300–600× más rápido", size=9.2, fill=C["blue"], weight=700, family=F_MONO))

    p.append(text(18, 150, "Sin bloquear el hilo principal ni forzar recalculos del navegador.", size=8.3, fill=C["muted"], italic=True))
    return svg_wrap(324, 165, "Comparación de velocidad entre medición en DOM y medición sobre canvas de Postext", "\n".join(p))


# ---------------------------------------------------------------------------
# 4. Convergence Loop (Cap. 2, 324 x 165)
# ---------------------------------------------------------------------------
def build_convergence_loop():
    p = []
    p.append(rect(4, 4, 316, 157, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(18, 25, "BUCLE DE CONVERGENCIA (HASTA 5 PASADAS)", size=8.3, fill=C["muted"], weight=700, tracking=1))

    boxes = [
        (18, 42, 82, 38, "1. Colocar", "Columnas y flotantes", C["white"], C["blue"]),
        (120, 42, 82, 38, "2. Comprobar", "Viudas, pies, saltos", C["white"], C["gold"]),
        (222, 42, 84, 38, "Convergido", "Geometría estable", C["teal_soft"], C["teal"]),
    ]
    for x, y, w, h, t, sub, bg, st in boxes:
        p.append(rect(x, y, w, h, fill=bg, stroke=st, sw=1.3, rx=5))
        p.append(text(x + w / 2, y + 16, t, size=9.5, fill=C["ink"], weight=700, anchor="middle"))
        p.append(text(x + w / 2, y + 29, sub, size=7.5, fill=C["muted"], anchor="middle"))

    p.append(arrow_h(102, 61, 118, color=C["blue"], sw=1.5))
    p.append(arrow_h(204, 61, 220, color=C["teal"], sw=1.5))
    p.append(text(211, 53, "ok", size=7.5, fill=C["teal"], weight=700, anchor="middle"))

    # Feedback adjust box
    p.append(rect(68, 108, 146, 36, fill=C["gold_soft"], stroke=C["gilt"], sw=1.3, rx=5))
    p.append(text(141, 123, "3. Ajustar conflictos", size=9.3, fill=C["gold"], weight=700, anchor="middle"))
    p.append(text(141, 136, "Mueve flotantes, equilibra y renumera", size=7.6, fill=C["muted"], anchor="middle"))

    # Arrows down from Comprobar to Ajustar, and back to Colocar
    p.append('  <path d="M 161 81 L 161 106" fill="none" stroke="#c0452f" stroke-width="1.5"/>')
    p.append('  <polygon points="161,108 157.5,101 164.5,101" fill="#c0452f"/>')
    p.append(text(167, 97, "conflicto", size=7.5, fill=C["vermilion"], weight=600))
    p.append('  <path d="M 68 126 L 59 126 L 59 83" fill="none" stroke="#8f6408" stroke-width="1.5"/>')
    p.append('  <polygon points="59,80 55.5,87 62.5,87" fill="#8f6408"/>')

    return svg_wrap(324, 165, "Bucle de convergencia de Postext: colocar, comprobar, ajustar y converger", "\n".join(p))


# ---------------------------------------------------------------------------
# 5. Markdown to Page (Cap. 3, 680 x 258)
# ---------------------------------------------------------------------------
def build_markdown_to_page():
    p = []
    # Left: Code editor
    p.append(rect(6, 6, 314, 246, fill=C["night"], stroke=C["ink"], sw=1, rx=8))
    p.append(text(20, 26, "CAPÍTULO EN MARKDOWN (.md)", size=8.2, fill=C["gilt"], weight=700, tracking=1.2))
    p.append(line(18, 34, 308, 34, stroke="#252932", sw=1))

    code_lines = [
        ("# Energía solar {lead=\"Cómo...\"}", "#93b4ff", 54),
        ("La :ref{id=\"fig-celda\"} muestra cómo", "#eef1f8", 74),
        ("la luz genera corriente[^1]. Pulsa", "#eef1f8", 89),
        (":chip[F5] para actualizar el cálculo.", "#9ee0d4", 104),
        ("", "", 116),
        (":::callout{type=\"concept\"}", "#e8c05a", 128),
        ("La energía se calcula con $E = h\\nu$.", "#f7ecd0", 143),
        (":::", "#e8c05a", 158),
        ("", "", 170),
        ("[^1]: Datos del observatorio en 2026.", "#b9bcc4", 184),
        (":index{term=\"energía solar\"}", "#f29c8e", 204),
    ]
    for txt, col_hex, cy in code_lines:
        if txt:
            p.append(text(20, cy, txt, size=9.2, fill=col_hex, family=F_MONO))

    p.append(text(20, 236, "Solo significado: ni un milímetro escrito a mano.", size=8.5, fill=C["mist"], italic=True))

    # Connecting color-coded arrows
    links = [
        (50, 56, C["blue"]),
        (72, 108, C["teal"]),
        (140, 146, C["gilt"]),
        (182, 212, C["muted"]),
    ]
    for y1, y2, col_hex in links:
        p.append(f'  <path d="M 322 {y1} C 344 {y1} 342 {y2} 364 {y2}" fill="none" stroke="{col_hex}" stroke-width="1.6" stroke-dasharray="3 2"/>')
        p.append(f'  <polygon points="366,{y2} 359,{y2-3.2} 359,{y2+3.2}" fill="{col_hex}"/>')

    # Right: Rendered page
    p.append(rect(368, 6, 306, 246, fill=C["white"], stroke=C["rule_strong"], sw=1.2, rx=6))
    # Opener band
    p.append(rect(368, 6, 306, 58, fill=C["blue"], rx=5))
    p.append(rect(368, 50, 306, 14, fill=C["blue"]))
    p.append(text(384, 24, "CAPÍTULO 4 · ENERGÍA", size=7.2, fill="#c9d5fb", weight=700, tracking=1.3))
    p.append(text(384, 44, "Energía solar", size=18, fill=C["white"], weight=700, family=F_DISP))
    p.append(text(384, 57, "Cómo convierte la luz en electricidad...", size=8.3, fill="#e4eafd", italic=True))
    p.append(text(656, 52, "4", size=34, fill="#4b68db", weight=700, family=F_DISP, anchor="end"))

    # Two columns inside rendered page
    # Left col: body + chip + footnote
    p.append(text(384, 82, "La ", size=8.6, fill=C["ink"], family=F_SERIF))
    p.append(text(398, 82, "Figura 4.1", size=8.6, fill=C["blue"], weight=700, family=F_SERIF))
    p.append(text(444, 82, " muestra cómo", size=8.6, fill=C["ink"], family=F_SERIF))
    p.append(text(384, 94, "la luz genera corriente¹. Pulsa", size=8.6, fill=C["ink"], family=F_SERIF))
    p.append(pill(384, 100, 22, 13, "F5", C["panel"], C["ink"], C["rule_strong"], size=7.8, weight=700))
    p.append(text(411, 109.5, "para actualizar.", size=8.6, fill=C["ink"], family=F_SERIF))

    # Callout in left col
    p.append(rect(384, 124, 132, 46, fill=C["gold_soft"], stroke=C["gold_mid"], sw=0.9, rx=3))
    p.append(rect(384, 124, 3, 46, fill=C["gilt"]))
    p.append(text(394, 137, "IDEA CLAVE", size=7.2, fill=C["gold"], weight=700, tracking=1))
    p.append(text(394, 151, "La energía se calcula con", size=8, fill=C["ink"]))
    p.append(text(394, 162, "E = hν", size=9.2, fill=C["ink"], italic=True, family=F_SERIF))

    # Footnote at bottom of left col
    p.append(line(384, 200, 444, 200, stroke=C["rule_strong"], sw=0.7))
    p.append(text(384, 212, "1. Datos del observatorio en 2026.", size=7.5, fill=C["muted"]))
    p.append(text(384, 226, "↳ Entrada registrada en Índice", size=7.3, fill=C["vermilion"], italic=True))

    # Right col: floated figure + prose
    p.append(rect(528, 76, 130, 56, fill=C["teal_soft"], stroke=C["teal"], sw=1, rx=3))
    p.append(text(593, 100, "Figura 4.1", size=9.5, fill=C["teal"], weight=700, anchor="middle"))
    p.append(text(593, 114, "Flotante automático", size=7.8, fill=C["muted"], anchor="middle"))
    p.append(text_lines(528, 144, 130, 9, pitch=8.5, fill=C["line_grey"], last_frac=0.78))

    return svg_wrap(680, 258, "Transformación de Markdown enriquecido en una página compuesta de Postext", "\n".join(p))


# ---------------------------------------------------------------------------
# 6. Knuth-Plass Comparison (Cap. 4, 680 x 238)
# ---------------------------------------------------------------------------
def build_knuth_plass():
    p = []
    # Top half: Greedy vs Optimal side by side
    # Left: Greedy
    p.append(rect(6, 6, 326, 132, fill=C["vermilion_soft"], stroke=C["vermilion_mid"], sw=1, rx=7))
    p.append(pill(18, 16, 152, 18, "CORTE VORAZ (LÍNEA A LÍNEA)", C["vermilion"], C["white"], size=7.6))
    p.append(text(180, 28, "Espacios desiguales", size=8.6, fill=C["vermilion"], weight=600))
    p.append(rect(18, 42, 302, 84, fill=C["white"], stroke=C["vermilion_mid"], sw=0.8, rx=4))

    # Simulate uneven greedy lines with visible rivers
    greedy_rows = [
        [(26, 44), (76, 52), (134, 48), (188, 60), (254, 56)],
        [(26, 64), (104, 72), (190, 54), (258, 52)],  # wide gaps!
        [(26, 58), (100, 68), (186, 60), (262, 48)],  # river aligned!
        [(26, 42), (74, 48), (128, 54), (188, 52), (246, 64)],
        [(26, 36)],  # runt word!
    ]
    # Highlight river & runt
    p.append(rect(91, 61, 12, 32, fill="#f7cdc4", rx=2))
    p.append(rect(172, 61, 14, 32, fill="#f7cdc4", rx=2))
    for r_idx, row in enumerate(greedy_rows):
        ry = 52 + r_idx * 14
        for wx, ww in row:
            fill = C["vermilion"] if r_idx == 4 else C["line_dark"]
            p.append(rect(wx, ry, ww, 5.5, fill=fill, rx=1.5))
    p.append(text(74, 114, "← palabra suelta (línea corta) y ríos blancos", size=7.8, fill=C["vermilion"], weight=600))

    # Right: Knuth-Plass Optimal
    p.append(rect(348, 6, 326, 132, fill=C["gold_soft"], stroke=C["gold_mid"], sw=1.2, rx=7))
    p.append(pill(360, 16, 178, 18, "KNUTH–PLASS (PÁRRAFO ENTERO)", C["gold"], C["white"], size=7.6))
    p.append(text(548, 28, "Gris tipográfico parejo", size=8.6, fill=C["gold"], weight=700))
    p.append(rect(360, 42, 302, 84, fill=C["white"], stroke=C["gold_mid"], sw=0.8, rx=4))

    kp_rows = [
        [(368, 46), (420, 54), (480, 48), (534, 58), (598, 54)],
        [(368, 52), (426, 58), (490, 46), (542, 54), (602, 50)],
        [(368, 48), (422, 60), (488, 52), (546, 48), (600, 52)],
        [(368, 56), (430, 46), (482, 56), (544, 52), (602, 50)],
        [(368, 50), (424, 54), (484, 62)],
    ]
    for r_idx, row in enumerate(kp_rows):
        ry = 52 + r_idx * 14
        for wx, ww in row:
            p.append(rect(wx, ry, ww, 5.5, fill=C["ink"], rx=1.5, opacity=0.78))
    p.append(text(560, 114, "✓ ritmo uniforme", size=8, fill=C["teal"], weight=700))

    # Bottom half: Box / Glue / Penalty anatomy
    p.append(rect(6, 150, 668, 82, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(20, 168, "MODELO INTERNO DE UNA LÍNEA: CAJAS, GOMAS Y PENALIZACIONES", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Sequence of elements
    p.append(rect(22, 178, 72, 26, fill=C["white"], stroke=C["ink"], sw=1.2, rx=4))
    p.append(text(58, 195, "Cada", size=10.5, fill=C["ink"], weight=600, family=F_SERIF, anchor="middle"))

    p.append(rect(98, 182, 40, 18, fill=C["gold_soft"], stroke=C["gilt"], sw=1, dash="3 2", rx=3))
    p.append(text(118, 194, "↔", size=10, fill=C["gold"], weight=700, anchor="middle"))

    p.append(rect(142, 178, 92, 26, fill=C["white"], stroke=C["ink"], sw=1.2, rx=4))
    p.append(text(188, 195, "párrafo", size=10.5, fill=C["ink"], weight=600, family=F_SERIF, anchor="middle"))

    p.append(rect(238, 182, 40, 18, fill=C["gold_soft"], stroke=C["gilt"], sw=1, dash="3 2", rx=3))
    p.append(text(258, 194, "↔", size=10, fill=C["gold"], weight=700, anchor="middle"))

    p.append(rect(282, 178, 42, 26, fill=C["white"], stroke=C["ink"], sw=1.2, rx=4))
    p.append(text(303, 195, "se", size=10.5, fill=C["ink"], weight=600, family=F_SERIF, anchor="middle"))

    p.append(rect(328, 182, 40, 18, fill=C["gold_soft"], stroke=C["gilt"], sw=1, dash="3 2", rx=3))
    p.append(text(348, 194, "↔", size=10, fill=C["gold"], weight=700, anchor="middle"))

    p.append(rect(372, 178, 74, 26, fill=C["white"], stroke=C["ink"], sw=1.2, rx=4))
    p.append(text(409, 195, "equili", size=10.5, fill=C["ink"], weight=600, family=F_SERIF, anchor="middle"))

    p.append(rect(450, 180, 26, 22, fill=C["vermilion_soft"], stroke=C["vermilion"], sw=1.2, rx=4))
    p.append(text(463, 195, "-", size=12, fill=C["vermilion"], weight=700, anchor="middle"))

    p.append(rect(480, 178, 52, 26, fill=C["white"], stroke=C["ink"], sw=1.2, rx=4))
    p.append(text(506, 195, "bra", size=10.5, fill=C["ink"], weight=600, family=F_SERIF, anchor="middle"))

    # Legend right
    p.append(rect(552, 178, 10, 10, fill=C["white"], stroke=C["ink"], sw=1.1, rx=2))
    p.append(text(567, 186.5, "Caja (ancho fijo)", size=8.3, fill=C["ink"]))
    p.append(rect(552, 193, 10, 10, fill=C["gold_soft"], stroke=C["gilt"], sw=1, dash="2 1", rx=2))
    p.append(text(567, 201.5, "Goma (espacio elástico)", size=8.3, fill=C["gold"]))
    p.append(rect(552, 208, 10, 10, fill=C["vermilion_soft"], stroke=C["vermilion"], sw=1.1, rx=2))
    p.append(text(567, 216.5, "Penalización (guion)", size=8.3, fill=C["vermilion"]))

    p.append(text(22, 221, "Coste de línea: d = (1 + b + p)²   ·   Dos guiones seguidos suman +3000 deméritos.", size=8.3, fill=C["muted"], family=F_MONO))

    return svg_wrap(680, 238, "Comparación entre corte voraz y algoritmo Knuth-Plass con cajas, gomas y penalizaciones", "\n".join(p))


# ---------------------------------------------------------------------------
# 7. Widow, Orphan, Runt (Cap. 4, 324 x 178)
# ---------------------------------------------------------------------------
def build_widow_orphan_runt():
    p = []
    p.append(rect(4, 4, 316, 170, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(18, 24, "TRES DEFECTOS QUE POSTEXT ELIMINA", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # 3 mini cards
    cards = [
        (16, "Huérfana", "1.ª línea sola al pie"),
        (116, "Viuda", "Última línea sola arriba"),
        (216, "Línea corta", "1 palabra al final"),
    ]
    for cx, title, sub in cards:
        p.append(rect(cx, 34, 92, 128, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=5))
        p.append(text(cx + 46, 138, title, size=9, fill=C["ink"], weight=700, anchor="middle"))
        p.append(text(cx + 46, 152, sub, size=7.3, fill=C["muted"], anchor="middle"))

    # Card 1: Orphan (bottom of col)
    p.append(text_lines(24, 44, 76, 6, pitch=7, fill=C["line_grey"], last_frac=0.6))
    p.append(rect(24, 108, 76, 12, fill=C["vermilion_soft"], rx=2))
    p.append(rect(34, 112.5, 62, 3.2, fill=C["vermilion"], rx=1.5))

    # Card 2: Widow (top of col)
    p.append(rect(124, 42, 76, 12, fill=C["vermilion_soft"], rx=2))
    p.append(rect(126, 46.5, 42, 3.2, fill=C["vermilion"], rx=1.5))
    p.append(text_lines(124, 62, 76, 7, pitch=7, fill=C["line_grey"], indent=8, last_frac=0.72))

    # Card 3: Runt (single short word)
    p.append(text_lines(224, 46, 76, 5, pitch=7, fill=C["line_grey"], indent=8, last_frac=1.0))
    p.append(rect(224, 80, 26, 10, fill=C["vermilion_soft"], rx=2))
    p.append(rect(226, 83.5, 18, 3.2, fill=C["vermilion"], rx=1.5))
    p.append(text(254, 88, "← sola", size=7.2, fill=C["vermilion"], weight=700))
    p.append(text_lines(224, 98, 76, 3, pitch=7, fill=C["line_grey"], indent=8, last_frac=0.8))

    return svg_wrap(324, 178, "Ilustración de huérfana, viuda y línea corta que Postext evita", "\n".join(p))


# ---------------------------------------------------------------------------
# 8. Page Geometry Spread (Cap. 5, 680 x 244)
# ---------------------------------------------------------------------------
def build_page_geometry():
    p = []
    p.append(rect(4, 4, 672, 236, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(text(20, 24, "ANATOMÍA DE UN PLIEGO EDITORIAL (210 × 280 MM · MÁRGENES EN ESPEJO)", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Bleed box around spread
    p.append(rect(134, 38, 412, 176, fill="none", stroke=C["vermilion"], sw=0.9, dash="4 3"))
    # Verso & Recto trim sheets
    p.append(rect(142, 46, 198, 160, fill=C["white"], stroke=C["ink"], sw=1.1))
    p.append(rect(340, 46, 198, 160, fill=C["white"], stroke=C["ink"], sw=1.1))
    # Spine shadow
    p.append(rect(336, 46, 8, 160, fill="#e9ecf2"))
    p.append(line(340, 46, 340, 206, stroke=C["ink"], sw=1.2))

    # Text areas (margins mirrored: outer wider or symmetric)
    # Verso text area: x=162..320 (w=158), y=68..188 (h=120)
    # Two cols: 74 + 10 gutter + 74
    for bx in (162, 246, 360, 444):
        p.append(rect(bx, 70, 74, 116, fill=C["gold_soft"], stroke=C["gold_mid"], sw=0.7))
        for gy in range(78, 186, 8):
            p.append(line(bx + 2, gy, bx + 72, gy, stroke="#e4d6b5", sw=0.6))
            p.append(rect(bx + 3, gy - 3, 66 if gy % 24 else 48, 2.5, fill=C["line_dark"], rx=1, opacity=0.55))

    # Running heads
    p.append(text(162, 62, "24  GUÍA DE POSTEXT", size=6.5, fill=C["gold"], weight=700))
    p.append(line(162, 65, 320, 65, stroke=C["rule_strong"], sw=0.6))
    p.append(text(518, 62, "LA PÁGINA Y LAS COLUMNAS  25", size=6.5, fill=C["gold"], weight=700, anchor="end"))
    p.append(line(360, 65, 518, 65, stroke=C["rule_strong"], sw=0.6))

    # Gutter highlight
    p.append(rect(236, 70, 10, 116, fill=C["blue_soft"], opacity=0.85))
    p.append(rect(434, 70, 10, 116, fill=C["blue_soft"], opacity=0.85))

    # Annotations left side
    ann_l = [
        (42, "Sangrado (3 mm)", C["vermilion"], 134),
        (63, "Cabecera y folio", C["gold"], 160),
        (100, "Margen exterior", C["ink"], 152),
        (138, "Caja de texto", C["ink"], 162),
        (178, "Rejilla de línea base", C["gold"], 166),
    ]
    for y, lbl, col_hex, x_end in ann_l:
        p.append(text(120, y + 3, lbl, size=8.4, fill=col_hex, weight=600, anchor="end"))
        p.append(line(124, y, x_end, y, stroke=col_hex, sw=0.9))
        p.append(f'  <circle cx="{x_end}" cy="{y}" r="2.2" fill="{col_hex}"/>')

    # Annotations right side
    ann_r = [
        (56, "Corte (trim)", C["ink"], 538),
        (92, "Medianil (8–9 mm)", C["blue"], 439),
        (134, "Margen interior (lomo)", C["ink"], 350),
        (172, "Espejo par / impar", C["teal"], 528),
    ]
    for y, lbl, col_hex, x_start in ann_r:
        p.append(text(558, y + 3, lbl, size=8.4, fill=col_hex, weight=600, anchor="start"))
        p.append(line(x_start, y, 554, y, stroke=col_hex, sw=0.9))
        p.append(f'  <circle cx="{x_start}" cy="{y}" r="2.2" fill="{col_hex}"/>')

    p.append(text(340, 226, "Página par (verso · izquierda)     ·     Pliegue del lomo     ·     Página impar (recto · derecha)", size=8.4, fill=C["muted"], anchor="middle"))

    return svg_wrap(680, 244, "Anatomía de un pliego editorial con sangrado, márgenes espejo, columnas y rejilla de línea base", "\n".join(p))


# ---------------------------------------------------------------------------
# 9. Column Structures (Cap. 5, 680 x 178)
# ---------------------------------------------------------------------------
def build_column_structures():
    p = []
    p.append(rect(4, 4, 672, 170, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    specs = [
        (24, "Una columna", "single · novelas, ensayos y tesis"),
        (246, "Dos columnas", "double · manuales, revistas y guías"),
        (468, "Columna y media", "one-and-a-half · libros de texto y notas"),
    ]
    for idx, (x, title, sub) in enumerate(specs):
        p.append(rect(x, 16, 188, 146, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=6))
        # Page graphic inside
        px, py, pw, ph = x + 38, 26, 112, 92
        p.append(rect(px, py, pw, ph, fill="#fcfcfd", stroke=C["rule"], sw=0.9, rx=2))
        if idx == 0:
            p.append(text_lines(px + 12, py + 12, 88, 10, pitch=7, fill=C["line_dark"], indent=8, last_frac=0.68))
        elif idx == 1:
            p.append(text_lines(px + 8, py + 12, 44, 10, pitch=7, fill=C["line_dark"], last_frac=0.72))
            p.append(text_lines(px + 60, py + 12, 44, 10, pitch=7, fill=C["line_dark"], indent=6, last_frac=0.62))
            p.append(line(px + 56, py + 10, px + 56, py + 84, stroke=C["gold_mid"], sw=0.8, dash="2 2"))
        else:
            p.append(text_lines(px + 8, py + 12, 62, 10, pitch=7, fill=C["line_dark"], last_frac=0.75))
            # Lateral float column
            p.append(rect(px + 75, py + 12, 29, 24, fill=C["gold_soft"], stroke=C["gilt"], sw=0.9, rx=2))
            p.append(rect(px + 75, py + 44, 29, 18, fill=C["blue_soft"], stroke=C["blue"], sw=0.8, rx=2))
            p.append(text_lines(px + 75, py + 68, 29, 3, pitch=5.5, h=2, fill=C["muted"], last_frac=0.8))
        p.append(text(x + 94, 136, title, size=10, fill=C["ink"], weight=700, anchor="middle"))
        p.append(text(x + 94, 150, sub, size=7.8, fill=C["muted"], anchor="middle"))

    return svg_wrap(680, 178, "Las tres estructuras de columnas en Postext: una columna, dos columnas y columna y media", "\n".join(p))


# ---------------------------------------------------------------------------
# 10. Baseline & Balance (Cap. 5, 324 x 186)
# ---------------------------------------------------------------------------
def build_baseline_and_balance():
    p = []
    p.append(rect(4, 4, 316, 178, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(18, 24, "REJILLA DE LÍNEA BASE Y EQUILIBRIO", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Left: Before (unbalanced)
    p.append(rect(16, 36, 136, 114, fill=C["white"], stroke=C["vermilion_mid"], sw=1, rx=4))
    p.append(text_lines(24, 46, 54, 11, pitch=8, fill=C["line_grey"], last_frac=0.75))
    # Right col misaligned and short
    p.append(rect(88, 49, 54, 5, fill=C["vermilion"], rx=1.5))
    p.append(text_lines(88, 60, 54, 6, pitch=8.5, fill=C["line_grey"], last_frac=0.6))
    p.append(rect(88, 114, 54, 24, fill=C["vermilion_soft"], stroke=C["vermilion"], sw=0.8, dash="3 2", rx=2))
    p.append(text(115, 129, "hueco", size=7.5, fill=C["vermilion"], weight=700, anchor="middle"))
    p.append(text(84, 166, "Sin equilibrio", size=8.6, fill=C["vermilion"], weight=700, anchor="middle"))

    p.append(arrow_h(155, 92, 170, color=C["gold"], sw=1.6))

    # Right: After (locked & balanced)
    p.append(rect(172, 36, 136, 114, fill=C["white"], stroke=C["gold"], sw=1.2, rx=4))
    for gy in range(48, 144, 8):
        p.append(line(176, gy, 304, gy, stroke=C["gold_soft"], sw=1))
    p.append(text_lines(180, 46, 54, 11, pitch=8, fill=C["ink"], last_frac=0.8))
    p.append(rect(244, 54, 54, 4.5, fill=C["gold"], rx=1.5))
    p.append(text_lines(244, 70, 54, 8, pitch=8, fill=C["ink"], last_frac=0.82))
    p.append(line(180, 136, 298, 136, stroke=C["teal"], sw=1.3))
    p.append(text(240, 166, "A la par sobre la rejilla", size=8.6, fill=C["teal"], weight=700, anchor="middle"))

    return svg_wrap(324, 186, "Comparación antes y después de la rejilla de línea base y el equilibrio de columnas", "\n".join(p))


# ---------------------------------------------------------------------------
# 11. Float Placement & Safe Zone (Cap. 6, 680 x 222)
# ---------------------------------------------------------------------------
def build_float_placement():
    p = []
    # Left: Ordered float slot search
    p.append(rect(6, 6, 404, 210, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(text(20, 26, "ORDEN EN QUE POSTEXT BUSCA HUECO PARA UN FLOTANTE", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Two facing schematic pages
    p.append(rect(20, 38, 178, 152, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=4))
    p.append(rect(214, 38, 182, 152, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=4))

    # Reference highlight in page 1 col 1
    p.append(text_lines(28, 48, 76, 4, pitch=7, fill=C["line_grey"], last_frac=0.9))
    p.append(rect(28, 76, 76, 12, fill=C["gold_soft"], stroke=C["gilt"], sw=1, rx=2))
    p.append(text(66, 84.5, ":ref{id=\"fig\"}", size=7.8, fill=C["gold"], weight=700, family=F_MONO, anchor="middle"))
    p.append(text_lines(28, 94, 76, 4, pitch=7, fill=C["line_grey"]))
    # Slot 1: bottom of same col
    p.append(rect(28, 130, 76, 50, fill=C["blue_soft"], stroke=C["blue"], sw=1.2, rx=3))
    p.append(text(66, 152, "1.º", size=12, fill=C["blue"], weight=700, anchor="middle"))
    p.append(text(66, 166, "Pie de columna", size=7.5, fill=C["blue_dark"], anchor="middle"))

    # Slot 2 & 3 on page 1 col 2
    p.append(rect(112, 48, 78, 48, fill=C["teal_soft"], stroke=C["teal"], sw=1.1, rx=3))
    p.append(text(151, 70, "2.º", size=12, fill=C["teal"], weight=700, anchor="middle"))
    p.append(text(151, 83, "Cabeza siguiente", size=7.4, fill=C["teal"], anchor="middle"))
    p.append(text_lines(112, 102, 78, 4, pitch=7, fill=C["line_grey"]))
    p.append(rect(112, 134, 78, 46, fill=C["panel"], stroke=C["muted"], sw=1, dash="3 2", rx=3))
    p.append(text(151, 154, "3.º", size=11, fill=C["muted"], weight=700, anchor="middle"))
    p.append(text(151, 167, "Pie siguiente", size=7.4, fill=C["muted"], anchor="middle"))

    # Slot 4 on page 2: full page top band
    p.append(rect(224, 48, 162, 52, fill=C["gold_soft"], stroke=C["gold"], sw=1.2, rx=3))
    p.append(text(305, 70, "4.º · Banda de página completa", size=9, fill=C["gold"], weight=700, anchor="middle"))
    p.append(text(305, 84, "Para figuras o tablas anchas (span=\"page\")", size=7.5, fill=C["muted"], anchor="middle"))
    p.append(text_lines(224, 110, 76, 10, pitch=7, fill=C["line_grey"], last_frac=0.75))
    p.append(text_lines(310, 110, 76, 10, pitch=7, fill=C["line_grey"], last_frac=0.82))
    p.append(text(208, 206, "Regla de oro: nunca aparece antes de la frase que lo cita.", size=8.4, fill=C["ink"], weight=600, anchor="middle"))

    # Right: Safe zone visual
    p.append(rect(422, 6, 252, 210, fill=C["gold_soft"], stroke=C["gold_mid"], sw=1, rx=8))
    p.append(text(436, 26, "ZONA SEGURA EN FOTOGRAFÍAS", size=8.2, fill=C["gold"], weight=700, tracking=1))
    # Full photo frame
    p.append(rect(438, 38, 220, 116, fill="#d7e2ec", stroke=C["ink"], sw=1, rx=4))
    # Decorative mountains/horizon inside photo
    p.append('  <polygon points="439,153 488,92 536,153" fill="#9fb5c9"/>')
    p.append('  <polygon points="512,153 566,76 624,153" fill="#6f8ca8"/>')
    p.append('  <circle cx="598" cy="64" r="14" fill="#e8ba4c"/>')
    # Safe area dashed box
    p.append(rect(490, 52, 130, 86, fill="none", stroke=C["vermilion"], sw=1.6, dash="5 3", rx=2))
    p.append(pill(502, 43, 106, 16, "ZONA SEGURA (safeArea)", C["vermilion"], C["white"], size=7.2))
    p.append(text(438, 174, "El motor puede recortar los bordes sobrantes", size=8.4, fill=C["ink"], weight=600))
    p.append(text(438, 187, "para equilibrar la columna sin cortar nunca", size=8.4, fill=C["ink"]))
    p.append(text(438, 200, "el motivo principal de la fotografía.", size=8.4, fill=C["ink"]))

    return svg_wrap(680, 222, "Orden de colocación de flotantes y funcionamiento de la zona segura en imágenes", "\n".join(p))


# ---------------------------------------------------------------------------
# 12. Book Anatomy & Multilingual Editions (Cap. 7, 680 x 240)
# ---------------------------------------------------------------------------
def build_book_anatomy_editions():
    p = []
    # Top strip: Book anatomy
    p.append(rect(4, 4, 672, 118, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(text(18, 22, "ANATOMÍA DE UN LIBRO COMPLETO", size=8.2, fill=C["muted"], weight=700, tracking=1))

    pages = [
        ("Cubierta", "style=cover", C["night"], C["gilt"], True),
        ("Índice", ":::toc", C["white"], C["blue"], False),
        ("Portadilla", ":::part", C["gold"], C["white"], True),
        ("Apertura", "H1 + capitular", C["white"], C["gold"], False),
        ("Pliego", "cabeceras", C["white"], C["teal"], False),
        ("Analítico", ":::index", C["white"], C["vermilion"], False),
    ]
    for i, (t, sub, bg, acc, dark) in enumerate(pages):
        x = 20 + i * 108
        p.append(rect(x, 32, 92, 62, fill=bg, stroke=C["ink"] if dark else C["rule_strong"], sw=1, rx=4))
        if i == 0:
            p.append(rect(x + 10, 42, 48, 4, fill=C["gilt"], rx=1.5))
            p.append(rect(x + 10, 52, 64, 9, fill=C["white"], rx=2))
            p.append(rect(x + 10, 68, 40, 3, fill=C["mist"], rx=1.5))
        elif i == 1:
            p.append(rect(x, 32, 92, 5, fill=C["blue"], rx=2))
            p.append(text_lines(x + 8, 44, 74, 6, pitch=7, fill=C["line_dark"], last_frac=0.8))
        elif i == 2:
            p.append(rect(x, 78, 92, 16, fill=C["ink"], rx=2))
            p.append(text(x + 12, 60, "II", size=20, fill=C["white"], weight=700, family=F_DISP))
            p.append(rect(x + 12, 68, 48, 3.5, fill=C["white"], rx=1.5))
        elif i == 3:
            p.append(rect(x, 32, 92, 22, fill=C["gold"], rx=2))
            p.append(rect(x + 8, 60, 12, 12, fill=C["gold"], rx=1.5))
            p.append(text_lines(x + 24, 60, 22, 3, pitch=5, h=2, fill=C["line_dark"]))
            p.append(text_lines(x + 50, 60, 34, 5, pitch=5.5, h=2, fill=C["line_dark"]))
        elif i == 4:
            p.append(line(x + 8, 41, x + 84, 41, stroke=C["teal"], sw=0.8))
            p.append(text_lines(x + 8, 47, 34, 7, pitch=5.8, h=2, fill=C["line_dark"]))
            p.append(text_lines(x + 48, 47, 36, 7, pitch=5.8, h=2, fill=C["line_dark"]))
        else:
            p.append(rect(x, 32, 92, 5, fill=C["vermilion"], rx=2))
            p.append(text_lines(x + 8, 44, 34, 7, pitch=6, h=2, fill=C["line_grey"], last_frac=0.6))
            p.append(text_lines(x + 48, 44, 34, 7, pitch=6, h=2, fill=C["line_grey"], last_frac=0.7))
        p.append(text(x + 46, 108, t, size=8.8, fill=C["ink"], weight=700, anchor="middle"))
        p.append(text(x + 46, 118, sub, size=7.4, fill=C["muted"], anchor="middle", family=F_MONO))

    # Bottom strip: One config + localized layers -> editions
    p.append(rect(4, 130, 672, 106, fill=C["gold_soft"], stroke=C["gold_mid"], sw=1, rx=8))
    p.append(text(18, 148, "UN SOLO ARCHIVO .POSTEXT · CONFIGURACIÓN POR CAPAS EN MÚLTIPLES IDIOMAS", size=8.2, fill=C["gold"], weight=700, tracking=1))

    p.append(rect(18, 158, 178, 66, fill=C["white"], stroke=C["gold"], sw=1.2, rx=5))
    p.append(text(30, 176, "config (base común)", size=9.5, fill=C["ink"], weight=700))
    p.append(text(30, 190, "Página, márgenes, paleta,", size=8, fill=C["muted"]))
    p.append(text(30, 202, "recuadros, rejilla y plantillas", size=8, fill=C["muted"]))
    p.append(text(30, 216, "Se edita una sola vez", size=7.8, fill=C["gold"], weight=700))

    p.append(text(210, 196, "+", size=16, fill=C["gold"], weight=700, anchor="middle"))

    p.append(rect(224, 158, 184, 66, fill=C["white"], stroke=C["blue"], sw=1.1, rx=5))
    p.append(text(236, 176, "localized.<idioma>", size=9.5, fill=C["blue_dark"], weight=700, family=F_MONO))
    p.append(text(236, 190, "Capítulos traducidos (.md)", size=8, fill=C["muted"]))
    p.append(text(236, 202, "Fuentes del alfabeto y dirección", size=8, fill=C["muted"]))
    p.append(text(236, 216, "Solo los campos distintos", size=7.8, fill=C["blue"], weight=700))

    p.append(arrow_h(414, 191, 444, color=C["gold"], sw=1.8))

    eds = [
        ("ES / EN / FR / DE", "Horizontal · Izq. → Der.", C["blue"]),
        ("Árabe (ar)", "Derecha → Izq. · Lomo der.", C["teal"]),
        ("Chino / Japonés", "Vertical · Lomo der.", C["vermilion"]),
    ]
    for i, (e, d, acc) in enumerate(eds):
        y = 156 + i * 24
        p.append(rect(448, y, 214, 20, fill=C["white"], stroke=C["rule_strong"], sw=0.9, rx=4))
        p.append(rect(448, y, 4, 20, fill=acc, rx=1))
        p.append(text(460, y + 13.5, e, size=8.4, fill=C["ink"], weight=700))
        p.append(text(654, y + 13.5, d, size=7.6, fill=C["muted"], anchor="end"))

    return svg_wrap(680, 240, "Anatomía del libro en Postext y capas de configuración para ediciones multilingües", "\n".join(p))


# ---------------------------------------------------------------------------
# 13. Composed Template Flow (Cap. 8, 680 x 244)
# ---------------------------------------------------------------------------
def build_composed_template_flow():
    p = []
    p.append(rect(4, 4, 672, 236, fill=C["teal_soft"], stroke=C["teal_mid"], sw=1, rx=8))
    p.append(text(20, 24, "SEPARACIÓN ESTRICTA EN PÁGINAS COMPUESTAS: FORMA EN LA PLANTILLA, PALABRAS EN EL MARKDOWN", size=8, fill=C["teal"], weight=700, tracking=0.8))

    # Step 1: Template in config
    p.append(rect(18, 36, 188, 174, fill=C["white"], stroke=C["teal"], sw=1.2, rx=6))
    p.append(pill(28, 44, 122, 17, "1. PLANTILLA (config)", C["teal"], C["white"], size=7.5))
    # Wireframe slots
    p.append(rect(30, 70, 164, 22, fill=C["panel"], stroke=C["teal"], sw=0.9, dash="3 2", rx=3))
    p.append(text(112, 84, "slot: title  (takes: h2)", size=7.8, fill=C["teal"], family=F_MONO, anchor="middle"))
    for k in range(3):
        p.append(rect(30 + k * 56, 100, 52, 62, fill=C["panel"], stroke=C["teal"], sw=0.9, dash="3 2", rx=3))
        p.append(text(56 + k * 56, 134, f"card {k+1}", size=7.5, fill=C["teal"], family=F_MONO, anchor="middle"))
    p.append(rect(30, 170, 164, 26, fill=C["gold_soft"], stroke=C["gilt"], sw=0.9, dash="3 2", rx=3))
    p.append(text(112, 186, "slot: key  (bottom-left)", size=7.8, fill=C["gold"], family=F_MONO, anchor="middle"))

    p.append(text(219, 126, "+", size=18, fill=C["teal"], weight=700, anchor="middle"))

    # Step 2: Markdown fences
    p.append(rect(232, 36, 200, 174, fill=C["night"], stroke=C["ink"], sw=1, rx=6))
    p.append(pill(242, 44, 126, 17, "2. MARKDOWN (.md)", C["gilt"], C["night"], size=7.5))
    md_lines = [
        ("::::page{template=\"sheet\"}", "#9ee0d4"),
        ("## Postext en una página", "#ffffff"),
        ("Texto introductorio...", "#c2c6cf"),
        ("", ""),
        (":::frame{slot=\"card\"", "#e8c05a"),
        ("         label=\"Escribir\"}", "#e8c05a"),
        ("Markdown y directivas.", "#eef1f8"),
        (":::", "#e8c05a"),
        (":::frame{slot=\"key\"}", "#93b4ff"),
        (":chip[Cmd+K] buscar", "#eef1f8"),
        ("::::", "#9ee0d4"),
    ]
    for i, (t, col_hex) in enumerate(md_lines):
        if t:
            p.append(text(242, 76 + i * 11.5, t, size=8.1, fill=col_hex, family=F_MONO))

    p.append(arrow_h(436, 122, 464, color=C["teal"], sw=2))

    # Step 3: Rendered composed page
    p.append(rect(468, 36, 194, 174, fill=C["white"], stroke=C["ink"], sw=1.2, rx=5))
    p.append(rect(468, 36, 194, 6, fill=C["teal"], rx=2))
    p.append(text(480, 58, "Postext en una página", size=11, fill=C["ink"], weight=700, family=F_DISP))
    p.append(rect(480, 63, 28, 2, fill=C["teal"]))
    p.append(text_lines(480, 71, 170, 2, pitch=6, h=2.4, fill=C["line_dark"], last_frac=0.75))
    for k, lbl in enumerate(["ESCRIBIR", "DISEÑAR", "PUBLICAR"]):
        cx = 480 + k * 58
        p.append(rect(cx, 92, 54, 68, fill=C["panel"], stroke=C["rule"], sw=0.8, rx=3))
        p.append(rect(cx + 4, 96, 44, 10, fill=C["teal"], rx=2))
        p.append(text(cx + 26, 103.5, lbl, size=5.8, fill=C["white"], weight=700, anchor="middle"))
        p.append(text_lines(cx + 5, 114, 44, 6, pitch=6.5, h=2.2, fill=C["line_dark"], last_frac=0.7))
    p.append(rect(480, 168, 170, 30, fill=C["gold_soft"], stroke=C["gold_mid"], sw=0.8, rx=3))
    p.append(rect(480, 168, 3, 30, fill=C["teal"]))
    p.append(text(490, 180, "ATAJOS Y CLAVES", size=6.5, fill=C["teal"], weight=700))
    p.append(text_lines(490, 186, 146, 2, pitch=5, h=2, fill=C["muted"], last_frac=0.8))

    p.append(text(340, 228, "Sin texto en la configuración: traducir la ficha solo toca el Markdown; rediseñarla solo toca la plantilla.", size=8.4, fill=C["teal"], weight=600, anchor="middle"))

    return svg_wrap(680, 244, "Cómo se combinan una plantilla de página y los bloques frame del Markdown para formar una página compuesta", "\n".join(p))


# ---------------------------------------------------------------------------
# 14. Overflow Cascade (Cap. 8, 324 x 182)
# ---------------------------------------------------------------------------
def build_overflow_cascade():
    p = []
    p.append(rect(4, 4, 316, 174, fill=C["panel"], stroke=C["rule"], sw=1, rx=7))
    p.append(text(18, 24, "CUANDO EL TEXTO NO CABE EN UN MARCO", size=8.2, fill=C["muted"], weight=700, tracking=1))

    steps = [
        ("1", "Crece y empuja", "El marco se alarga y desplaza el grupo inferior", C["teal"]),
        ("2", "Cede espacio", "Los marcos marcados como flexibles se compactan", C["blue"]),
        ("3", "Ajuste fino (fit)", "Compone texto o figura ligeramente más ceñido", C["gold"]),
        ("4", "Salta o avisa", "Continúa en marco enlazado / página nueva y avisa", C["vermilion"]),
    ]
    for i, (num, title, desc, acc) in enumerate(steps):
        y = 35 + i * 34
        p.append(rect(16, y, 292, 28, fill=C["white"], stroke=C["rule_strong"], sw=0.9, rx=5))
        p.append(rect(16, y, 26, 28, fill=acc, rx=4))
        p.append(text(29, y + 18, num, size=11, fill=C["white"], weight=700, anchor="middle"))
        p.append(text(52, y + 12.5, title, size=9, fill=C["ink"], weight=700))
        p.append(text(52, y + 23.5, desc, size=7.6, fill=C["muted"]))

    return svg_wrap(324, 182, "Cascada de cuatro pasos cuando el contenido desborda un marco en una página compuesta", "\n".join(p))


# ---------------------------------------------------------------------------
# 15. Sandbox & Six Views (Cap. 10, 680 x 242)
# ---------------------------------------------------------------------------
def build_sandbox_ui():
    p = []
    p.append(rect(4, 4, 672, 234, fill=C["night"], stroke=C["ink"], sw=1, rx=8))
    # Top bar
    p.append(rect(4, 4, 672, 28, fill="#191d26", rx=7))
    p.append(rect(4, 24, 672, 8, fill="#191d26"))
    p.append(text(20, 22, "POSTEXT SANDBOX", size=8.8, fill=C["gilt"], weight=700, tracking=1.4))
    # Six views tabs
    views = ["Canvas", "PDF", "Folio 3D", "HTML", "EPUB 3", "SCORM"]
    for i, v in enumerate(views):
        vx = 292 + i * 60
        active = i == 0
        p.append(rect(vx, 9, 55, 18, fill=C["vermilion"] if active else "#262b38", rx=4))
        p.append(text(vx + 27.5, 21, v, size=7.6, fill=C["white"] if active else C["mist"], weight=700 if active else 500, anchor="middle"))

    # Activity bar left
    p.append(rect(10, 38, 48, 192, fill="#151922", stroke="#293040", sw=0.8, rx=4))
    panels = ["Libros", "Texto", "Diseño", "Recur.", "Revisión", "Export.", "Capít."]
    for i, pn in enumerate(panels):
        py = 48 + i * 25
        active = i == 1
        p.append(rect(14, py, 40, 20, fill=C["vermilion"] if active else "#1f2430", rx=3))
        p.append(text(34, py + 13, pn, size=6.6, fill=C["white"] if active else C["mist"], weight=600, anchor="middle"))

    # Markdown editor pane
    p.append(rect(64, 38, 222, 192, fill="#12151d", stroke="#293040", sw=0.8, rx=4))
    p.append(text(74, 54, "10-el-sandbox.md", size=8, fill=C["gilt"], family=F_MONO, weight=600))
    p.append(line(72, 60, 278, 60, stroke="#252b38", sw=0.8))
    ed = [
        ("# El Sandbox {lead=\"...\"}", "#93b4ff"),
        ("", ""),
        ("El editor vive junto a la", "#e5e9f2"),
        ("página real: cada tecla", "#e5e9f2"),
        ("recompone el capítulo en", "#e5e9f2"),
        ("milisegundos sin recargar.", "#e5e9f2"),
        ("", ""),
        (":::callout{type=\"try\"}", "#e8c05a"),
        ("Cambia el tamaño de cuerpo", "#f5e8c2"),
        ("en Diseño › Tipografía.", "#f5e8c2"),
        (":::", "#e8c05a"),
    ]
    for i, (t, col_hex) in enumerate(ed):
        if t:
            p.append(text(74, 75 + i * 13, t, size=8.2, fill=col_hex, family=F_MONO))

    # Sync indicator
    p.append(pill(256, 206, 62, 16, "⇄ en vivo", C["vermilion"], C["white"], size=7.2))

    # Live preview pane (spread)
    p.append(rect(292, 38, 248, 192, fill="#222733", stroke="#32394a", sw=0.8, rx=4))
    # Spread pages
    p.append(rect(310, 52, 104, 148, fill=C["white"], rx=2))
    p.append(rect(416, 52, 104, 148, fill=C["white"], rx=2))
    p.append(rect(310, 52, 104, 34, fill=C["vermilion"], rx=1))
    p.append(text(318, 72, "El Sandbox", size=9.5, fill=C["white"], weight=700, family=F_DISP))
    p.append(text_lines(318, 96, 40, 12, pitch=7, h=2.2, fill=C["line_dark"], last_frac=0.75))
    p.append(text_lines(364, 96, 42, 7, pitch=7, h=2.2, fill=C["line_dark"], last_frac=0.8))
    p.append(rect(364, 150, 42, 34, fill=C["gold_soft"], stroke=C["vermilion"], sw=0.8, rx=2))
    p.append(rect(424, 64, 88, 42, fill=C["blue_soft"], stroke=C["blue"], sw=0.8, rx=2))
    p.append(text_lines(424, 116, 40, 10, pitch=7, h=2.2, fill=C["line_dark"], last_frac=0.7))
    p.append(text_lines(470, 116, 42, 10, pitch=7, h=2.2, fill=C["line_dark"], last_frac=0.85))
    p.append(text(416, 218, "Clic en una línea → salta al Markdown exacto", size=7.8, fill=C["mist"], anchor="middle"))

    # Right inspector / Checks panel
    p.append(rect(546, 38, 124, 192, fill="#151922", stroke="#293040", sw=0.8, rx=4))
    p.append(text(556, 54, "REVISIÓN (0 avisos)", size=7.4, fill=C["teal_mid"], weight=700, tracking=0.6))
    p.append(line(554, 60, 662, 60, stroke="#252b38", sw=0.8))
    checks = [
        ("✓ Fuentes OK", C["teal_mid"]),
        ("✓ Contraste AA", C["teal_mid"]),
        ("✓ 0 huérfanas", C["teal_mid"]),
        ("✓ 0 desbordes", C["teal_mid"]),
        ("✓ PDF/UA listo", C["teal_mid"]),
        ("✓ Preflight OK", C["gilt"]),
    ]
    for i, (ck, col_hex) in enumerate(checks):
        p.append(rect(554, 68 + i * 24, 108, 18, fill="#1e2432", rx=3))
        p.append(text(562, 80 + i * 24, ck, size=7.8, fill=col_hex, weight=600))

    return svg_wrap(680, 242, "Interfaz del Sandbox de Postext con barra de paneles, editor Markdown, vista previa sincronizada y panel de Revisión", "\n".join(p))


# ---------------------------------------------------------------------------
# 16. EPUB Fixed vs Reflowable (Cap. 10, 680 x 186)
# ---------------------------------------------------------------------------
def build_epub_renditions():
    p = []
    p.append(rect(4, 4, 672, 178, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))

    # Left: Fixed Layout
    p.append(rect(18, 16, 314, 154, fill=C["white"], stroke=C["vermilion_mid"], sw=1.1, rx=6))
    p.append(pill(30, 26, 134, 18, "EPUB 3 · MAQUETACIÓN FIJA", C["vermilion"], C["white"], size=7.4))
    # Tablet horizontal spread
    p.append(rect(36, 54, 164, 98, fill=C["ink"], rx=7))
    p.append(rect(44, 62, 74, 82, fill=C["white"], rx=1))
    p.append(rect(118, 62, 74, 82, fill=C["white"], rx=1))
    p.append(rect(44, 62, 74, 18, fill=C["vermilion"]))
    p.append(text_lines(49, 86, 30, 8, pitch=6, h=2, fill=C["line_dark"]))
    p.append(text_lines(83, 86, 30, 8, pitch=6, h=2, fill=C["line_dark"]))
    p.append(rect(124, 68, 62, 30, fill=C["gold_soft"], stroke=C["gilt"], sw=0.8, rx=2))
    p.append(text_lines(124, 104, 62, 5, pitch=6, h=2, fill=C["line_dark"]))
    p.append(text(212, 72, "Fiel al papel", size=9.5, fill=C["ink"], weight=700))
    p.append(text(212, 87, "Conserva cada", size=8, fill=C["muted"]))
    p.append(text(212, 99, "columna, folio,", size=8, fill=C["muted"]))
    p.append(text(212, 111, "figura y pliego.", size=8, fill=C["muted"]))
    p.append(text(212, 132, "Manuales, cómics", size=7.8, fill=C["vermilion"], weight=600))
    p.append(text(212, 144, "y libros de arte", size=7.8, fill=C["vermilion"], weight=600))

    # Right: Reflowable
    p.append(rect(348, 16, 314, 154, fill=C["white"], stroke=C["teal_mid"], sw=1.1, rx=6))
    p.append(pill(360, 26, 122, 18, "EPUB 3 · LIBRO FLUIDO", C["teal"], C["white"], size=7.4))
    # E-reader portrait
    p.append(rect(372, 52, 82, 102, fill=C["ink"], rx=7))
    p.append(rect(379, 60, 68, 84, fill="#f7f4ec", rx=2))
    p.append(text(385, 74, "Capítulo 3", size=8.5, fill=C["ink"], weight=700, family=F_DISP))
    p.append(text_lines(385, 82, 56, 8, pitch=6.8, h=2.4, fill=C["ink"], last_frac=0.7))
    # Phone portrait
    p.append(rect(466, 66, 52, 88, fill=C["ink"], rx=6))
    p.append(rect(471, 74, 42, 72, fill="#f7f4ec", rx=2))
    p.append(text_lines(475, 82, 34, 8, pitch=6.5, h=2.2, fill=C["ink"], last_frac=0.6))
    p.append(text(532, 72, "Adaptable", size=9.5, fill=C["ink"], weight=700))
    p.append(text(532, 87, "El lector elige", size=8, fill=C["muted"]))
    p.append(text(532, 99, "cuerpo, fuente y", size=8, fill=C["muted"]))
    p.append(text(532, 111, "modo nocturno.", size=8, fill=C["muted"]))
    p.append(text(532, 132, "Novelas, ensayos", size=7.8, fill=C["teal"], weight=600))
    p.append(text(532, 144, "y lectores e-ink", size=7.8, fill=C["teal"], weight=600))

    return svg_wrap(680, 186, "Dos salidas EPUB 3 desde el mismo libro: maquetación fija y libro fluido", "\n".join(p))


# ---------------------------------------------------------------------------
# 17. Print Cover Imposition Sheet (Cap. 11, 680 x 216)
# ---------------------------------------------------------------------------
def build_print_cover_sheet():
    p = []
    p.append(rect(4, 4, 672, 208, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(text(20, 24, "PLIEGO DE CUBIERTA PARA IMPRENTA (PRODUCTION + COVER.MD)", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Bleed outer frame
    p.append(rect(34, 38, 612, 136, fill="none", stroke=C["vermilion"], sw=1, dash="4 3"))
    # Panels: Left flap (74) | Back (200) | Spine (44) | Front (200) | Right flap (74) => total 592, centered x=44..636
    x_lf, w_lf = 44, 74
    x_bk, w_bk = 118, 200
    x_sp, w_sp = 318, 44
    x_fr, w_fr = 362, 200
    x_rf, w_rf = 562, 74
    y0, h0 = 46, 120

    # Background night
    p.append(rect(x_lf, y0, 592, h0, fill=C["night"], stroke=C["ink"], sw=1))
    # Fold dashed lines
    for fx in (x_bk, x_sp, x_fr, x_rf):
        p.append(line(fx, y0 - 8, fx, y0 + h0 + 8, stroke=C["gilt"], sw=1.1, dash="3 2"))

    # Left flap
    p.append(text(x_lf + w_lf / 2, y0 + 26, "SOLAPA", size=7.5, fill=C["gilt"], weight=700, anchor="middle"))
    p.append(text_lines(x_lf + 12, y0 + 38, 50, 7, pitch=7, h=2.2, fill="#4c5363", last_frac=0.65))

    # Back cover
    for k, col_hex in enumerate([C["blue"], C["gilt"], C["teal"], C["vermilion"]]):
        p.append(rect(x_bk + 18 + k * 14, y0 + 20, 10, 3, fill=col_hex))
    p.append(text(x_bk + 18, y0 + 40, "CONTRACUBIERTA", size=7.8, fill=C["mist"], weight=700, tracking=0.8))
    p.append(text_lines(x_bk + 18, y0 + 50, 146, 5, pitch=7.5, h=2.5, fill="#7c8496", last_frac=0.72))
    # Barcode placeholder
    p.append(rect(x_bk + 140, y0 + 92, 42, 18, fill=C["white"], rx=1.5))
    for bx in range(x_bk + 144, x_bk + 178, 3):
        p.append(line(bx, y0 + 95, bx, y0 + 106, stroke=C["ink"], sw=1 if bx % 6 else 1.8))

    # Spine
    p.append(rect(x_sp + 2, y0, w_sp - 4, h0, fill="#191d26"))
    p.append(f'  <text x="{x_sp + w_sp/2}" y="{y0 + h0/2}" font-family="{F_SANS}" font-size="7.8" font-weight="700" fill="{C["gilt"]}" text-anchor="middle" transform="rotate(90 {x_sp + w_sp/2} {y0 + h0/2})">POSTEXT · LOMO AUTO</text>')

    # Front cover
    p.append(rect(x_fr + 10, y0 + 8, w_fr - 20, 54, fill="#1b202c", stroke=C["gilt"], sw=0.8, rx=2))
    p.append(text(x_fr + w_fr / 2, y0 + 38, "Barniz brillo + Arte", size=8, fill=C["gilt"], anchor="middle", italic=True))
    p.append(text(x_fr + 18, y0 + 84, "Postext", size=19, fill=C["white"], weight=700, family=F_DISP))
    p.append(rect(x_fr + 18, y0 + 91, 28, 2, fill=C["gilt"]))
    p.append(text(x_fr + 18, y0 + 105, "CUBIERTA (tinta oro PANTONE 871 C)", size=7, fill=C["mist"], weight=600))

    # Right flap
    p.append(text(x_rf + w_rf / 2, y0 + 26, "SOLAPA", size=7.5, fill=C["gilt"], weight=700, anchor="middle"))
    p.append(text_lines(x_rf + 12, y0 + 38, 50, 7, pitch=7, h=2.2, fill="#4c5363", last_frac=0.72))

    # Bottom legend
    p.append(text(340, 196, "El grosor del lomo se calcula automáticamente a partir del número de páginas y el calibre real del papel en folio.paper.", size=8.4, fill=C["ink"], weight=600, anchor="middle"))

    return svg_wrap(680, 216, "Pliego de cubierta para imprenta con solapas, contracubierta, lomo automático, cubierta y barniz", "\n".join(p))


# ---------------------------------------------------------------------------
# 18. Bundle Ecosystem (Cap. 12, 680 x 236)
# ---------------------------------------------------------------------------
def build_bundle_ecosystem():
    p = []
    p.append(rect(4, 4, 672, 228, fill=C["panel"], stroke=C["rule"], sw=1, rx=8))
    p.append(text(20, 24, "UN ARCHIVO ABIERTO (.POSTEXT) EN EL CENTRO DE TODOS LOS FLUJOS DE TRABAJO", size=8.2, fill=C["muted"], weight=700, tracking=1))

    # Left: Bundle contents
    p.append(rect(18, 38, 258, 178, fill=C["white"], stroke=C["vermilion"], sw=1.4, rx=7))
    p.append(rect(18, 38, 258, 26, fill=C["vermilion"], rx=6))
    p.append(rect(18, 56, 258, 8, fill=C["vermilion"]))
    p.append(text(30, 55, "mi-libro.postext  (archivo ZIP)", size=9.2, fill=C["white"], weight=700, family=F_MONO))

    files = [
        ("preset.json", "Manifiesto y configuración", C["blue"]),
        ("chapters/<id>/*.md", "Capítulos por idioma", C["gold"]),
        ("resources/", "SVG, fotos y tablas", C["teal"]),
        ("fonts/*.woff2", "Fuentes tipográficas", C["vermilion"]),
        ("cover.md", "Textos de cubierta y lomo", C["muted"]),
    ]
    for i, (fn, desc, acc) in enumerate(files):
        y = 72 + i * 27
        p.append(rect(28, y, 238, 21, fill=C["panel"], stroke=C["rule"], sw=0.8, rx=4))
        p.append(rect(28, y, 3.5, 21, fill=acc, rx=1))
        p.append(text(38, y + 13.8, fn, size=8.1, fill=C["ink"], weight=700, family=F_MONO))
        p.append(text(258, y + 13.8, desc, size=7.6, fill=C["muted"], anchor="end"))

    # Right: 4 Ecosystem consumers
    consumers = [
        ("Sandbox web", "Edición visual, Folio 3D y revisión en el navegador", C["blue"]),
        ("CLI (postext)", "Compilación en terminal, CI/CD y modo --watch", C["gold"]),
        ("Word e InDesign", "Importación y exportación .docx y .idml sin perder estilos", C["teal"]),
        ("Agentes IA", "WebMCP en vivo + skill postext-port para migrar catálogos", C["vermilion"]),
    ]
    for i, (title, desc, acc) in enumerate(consumers):
        y = 38 + i * 46
        p.append(arrow_h(280, y + 19, 320, color=acc, sw=1.6))
        p.append(rect(324, y, 336, 38, fill=C["white"], stroke=C["rule_strong"], sw=1, rx=6))
        p.append(rect(324, y, 5, 38, fill=acc, rx=1.5))
        p.append(text(340, y + 16, title, size=9.8, fill=C["ink"], weight=700))
        p.append(text(340, y + 29, desc, size=8, fill=C["muted"]))

    return svg_wrap(680, 236, "Estructura de un archivo .postext y los cuatro flujos de trabajo que lo consumen", "\n".join(p))


# ---------------------------------------------------------------------------
# 19. Parte V — Arquitectura de integración y límites de responsabilidad
# ---------------------------------------------------------------------------
def build_dev_integration_arch() -> str:
    p = [rect(0, 0, 680, 216, fill=C["white"], stroke=C["rule"], sw=1, rx=8)]
    p.append(text(18, 22, "ARQUITECTURA DE INTEGRACIÓN: QUÉ HACE TU SISTEMA Y QUÉ RESUELVE POSTEXT", size=8.4, fill=C["indigo"], weight=700, tracking=1.0))

    # Left boundary: Your system
    p.append(rect(18, 34, 178, 166, fill=C["panel"], stroke=C["rule_strong"], sw=1, rx=6))
    p.append(pill(28, 44, 158, 20, "TU APLICACIÓN", C["indigo"], C["white"], size=8.2))
    p.append(text(107, 79, "CMS · Lector · React / Vue", size=8.2, fill=C["ink"], weight=600, anchor="middle"))
    sys_items = [
        ("Markdown + config", "Fuente de verdad en tu BD"),
        ("Usuarios y permisos", "Autoría, estados y flujos"),
        ("Anclas persistidas", "JSON por capítulo y revisión"),
    ]
    for i, (t1, t2) in enumerate(sys_items):
        yy = 90 + i * 33
        p.append(rect(28, yy, 158, 28, fill=C["white"], stroke=C["rule"], sw=0.8, rx=4))
        p.append(text(36, yy + 12, t1, size=8.1, fill=C["ink"], weight=700))
        p.append(text(36, yy + 22.5, t2, size=7.2, fill=C["muted"]))

    # Arrow app -> core
    p.append(arrow_h(198, 117, 232, color=C["indigo"], sw=1.8))

    # Center: Core postext
    p.append(rect(236, 46, 170, 142, fill=C["indigo_soft"], stroke=C["indigo_mid"], sw=1.2, rx=6))
    p.append(text(321, 68, "Núcleo postext", size=10.5, fill=C["indigo"], weight=700, anchor="middle"))
    p.append(text(321, 82, "postext · postext/worker", size=7.6, fill=C["muted"], family=F_MONO, anchor="middle"))
    core_boxes = [
        ("buildDocument()", "Markdown + config -> VDT"),
        ("postext/geometry", "rangos UTF-16 <-> píxeles"),
        ("postext/annotate", "anclas, ediciones y marcas"),
    ]
    for i, (fn, desc) in enumerate(core_boxes):
        yy = 92 + i * 30
        p.append(rect(246, yy, 150, 25, fill=C["white"], stroke=C["indigo_mid"], sw=0.8, rx=4))
        p.append(text(254, yy + 11.2, fn, size=7.8, fill=C["indigo"], weight=700, family=F_MONO))
        p.append(text(254, yy + 21, desc, size=7.1, fill=C["muted"]))

    # Right: 3 surfaces
    surfaces = [
        ("Visor interactivo", "postext-viewer", "Canvas virtualizado, zoom, pliegos y selección", C["blue"], C["blue_soft"], C["blue_mid"]),
        ("Editor en página", "postext-viewer/editor", "Cursor, IME, applyEdit, deshacer y 8,3 ms/tecla", C["teal"], C["teal_soft"], C["teal_mid"]),
        ("Servidor y salidas", "postext-pdf · CLI", "Node/Skia, PNG con marcas, PDF/X, EPUB e IDML", C["vermilion"], C["vermilion_soft"], C["vermilion_mid"]),
    ]
    for i, (title, pkg, desc, col, bg, bdr) in enumerate(surfaces):
        yy = 36 + i * 57
        cy = yy + 24
        p.append(f'  <path d="M406 117 C424 117 422 {cy} 440 {cy}" fill="none" stroke="{col}" stroke-width="1.6"/>')
        p.append(f'  <polygon points="444,{cy} 437,{cy-3.5} 437,{cy+3.5}" fill="{col}"/>')
        p.append(rect(446, yy, 216, 48, fill=bg, stroke=bdr, sw=1, rx=5))
        p.append(text(456, yy + 17, title, size=9.2, fill=col, weight=700))
        p.append(text(652, yy + 16.5, pkg, size=7.2, fill=C["muted"], weight=600, family=F_MONO, anchor="end"))
        p.append(text(456, yy + 34, desc, size=7.6, fill=C["ink"]))

    return svg_wrap(680, 216, "Arquitectura de integración entre tu aplicación, el núcleo postext y los paquetes de visor, edición y servidor", "\n".join(p))


# ---------------------------------------------------------------------------
# 20. Parte V — Geometría UTF-16 <-> página y estados de resolveAnchor
# ---------------------------------------------------------------------------
def build_dev_geometry_anchors() -> str:
    p = [rect(0, 0, 680, 222, fill=C["white"], stroke=C["rule"], sw=1, rx=8)]
    p.append(text(18, 22, "DEL RANGO UTF-16 A LAS CAJAS DE PÁGINA Y SUPERVIVENCIA DE ANCLAS", size=8.4, fill=C["indigo"], weight=700, tracking=1.0))

    # Left: Markdown source + anchor context
    p.append(rect(18, 34, 248, 128, fill=C["panel"], stroke=C["rule_strong"], sw=0.9, rx=6))
    p.append(text(30, 51, "Markdown del capítulo (índices UTF-16)", size=8.5, fill=C["indigo"], weight=700))
    p.append(rect(28, 59, 228, 92, fill=C["white"], stroke=C["rule"], sw=0.8, rx=4))
    p.append(text(36, 75, "00: # El colmenar", size=7.9, fill=C["muted"], family=F_MONO))
    p.append(text(36, 91, "19: Al alba revisó ", size=7.9, fill=C["muted"], family=F_MONO))
    p.append(rect(134, 80, 114, 15, fill=C["gold_soft"], stroke=C["gold_mid"], sw=0.9, rx=3))
    p.append(text(139, 91, "las colmenas", size=7.9, fill=C["gold"], weight=700, family=F_MONO))
    p.append(text(36, 108, "52: con calma antes del sol.", size=7.9, fill=C["muted"], family=F_MONO))
    p.append(rect(36, 120, 212, 23, fill=C["indigo_soft"], rx=4))
    p.append(text(43, 134.5, "before (32) | text: 38..50 | after (32)", size=7.4, fill=C["indigo"], weight=600, family=F_MONO))

    # Center arrows
    p.append(arrow_h(272, 82, 386, color=C["gold"], sw=1.8))
    p.append(text(329, 74, "rangeRects() / caretRect()", size=7.5, fill=C["gold"], weight=700, family=F_MONO, anchor="middle"))
    p.append(arrow_h(386, 120, 272, color=C["blue"], sw=1.8))
    p.append(text(329, 135, "caretAt() / wordAt() / blockAt()", size=7.5, fill=C["blue"], weight=700, family=F_MONO, anchor="middle"))

    # Right: Rendered page geometry
    p.append(rect(392, 34, 270, 128, fill=C["panel_warm"], stroke=C["rule_strong"], sw=0.9, rx=6))
    p.append(text(404, 51, "Página maquetada (píxeles del pliego)", size=8.5, fill=C["ink"], weight=700))
    p.append(rect(404, 59, 246, 92, fill=C["white"], stroke=C["rule"], sw=0.8, rx=4))
    p.append(text(416, 76, "El colmenar", size=10.5, fill=C["ink"], weight=700, family=F_DISP))
    # Highlighted quad + baseline + caret
    p.append(rect(474, 84, 86, 15, fill=C["gold_soft"], stroke=C["gold"], sw=1.1, rx=2))
    p.append(line(474, 97.5, 560, 97.5, stroke=C["blue"], sw=1.5))
    p.append(text(416, 95, "Al alba revisó las colmenas", size=8.8, fill=C["ink"], family=F_SERIF))
    # Caret vertical bar
    p.append(line(560, 82, 560, 100, stroke=C["vermilion"], sw=1.8))
    p.append(text(416, 111, "con calma antes de salir el sol.", size=8.8, fill=C["ink"], family=F_SERIF))
    # Legend inside page
    p.append(text(416, 129, "quad + baseline", size=7.3, fill=C["gold"], weight=700, family=F_MONO))
    p.append(text(508, 129, "caret + affinity", size=7.3, fill=C["vermilion"], weight=700, family=F_MONO))
    p.append(text(416, 142, "Funciona igual en RTL, vertical y marcos girados", size=7.1, fill=C["muted"]))

    # Bottom strip: 4 resolveAnchor states
    p.append(text(18, 180, "Estados que devuelve resolveAnchor(nuevoMarkdown, ancla):", size=8.1, fill=C["ink"], weight=700))
    states = [
        ("exact", "Mismas posiciones", C["teal"], C["teal_soft"]),
        ("moved", "Desplazada y única", C["blue"], C["blue_soft"]),
        ("ambiguous", "Varios candidatos", C["gold"], C["gold_soft"]),
        ("orphaned", "Texto eliminado", C["vermilion"], C["vermilion_soft"]),
    ]
    for i, (st, desc, fg, bg) in enumerate(states):
        xx = 18 + i * 164
        p.append(rect(xx, 188, 154, 24, fill=bg, rx=4))
        p.append(text(xx + 8, 203.5, st, size=7.9, fill=fg, weight=700, family=F_MONO))
        p.append(text(xx + 146, 203.5, desc, size=7.3, fill=C["ink"], anchor="end"))

    return svg_wrap(680, 222, "Correspondencia entre índices UTF-16 del Markdown, cajas de geometría en página y estados de resolveAnchor", "\n".join(p))


# ---------------------------------------------------------------------------
# 21. Parte V — Espécimen visual de las 7 marcas de layoutAnnotations
# ---------------------------------------------------------------------------
def build_dev_annotation_marks() -> str:
    p = [rect(0, 0, 680, 214, fill=C["white"], stroke=C["rule"], sw=1, rx=8)]
    p.append(text(18, 22, "ESPÉCIMEN VISUAL: LAS SIETE MARCAS DE LAYOUTANNOTATIONS SOBRE UNA PÁGINA", size=8.4, fill=C["indigo"], weight=700, tracking=1.0))

    # Left: Mini page specimen with real visual marks
    p.append(rect(18, 34, 426, 166, fill=C["panel_warm"], stroke=C["rule_strong"], sw=0.9, rx=6))
    # Text area box inside mini page (leaving outer margin on right for note flags)
    p.append(rect(28, 42, 340, 150, fill=C["white"], stroke=C["rule"], sw=0.7, rx=3))

    # Line 1: highlight + underline
    p.append(rect(40, 56, 86, 15, fill="#c08300", opacity="0.28", rx=2))
    p.append(line(184, 70, 258, 70, stroke="#2f6fd6", sw=1.5))
    p.append(text(42, 67, "El tipógrafo revisa cada línea compuesta con rigor", size=9.2, fill=C["ink"], family=F_SERIF))

    # Line 2: strike + replace (with pill above!)
    p.append(text(42, 99, "y corrige cualquier ", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(text(129, 99, "descuido", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(line(128, 95.5, 171, 95.5, stroke="#d6322b", sw=1.4))
    p.append(text(175, 99, "antes de ", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(text(219, 99, "mandar", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(line(218, 95.5, 256, 95.5, stroke="#d6322b", sw=1.4))
    # Replace pill above "mandar"
    p.append(rect(214, 77, 46, 13, fill=C["white"], stroke="#d6322b", sw=0.9, rx=2.5))
    p.append(text(237, 86.2, "enviar", size=7.3, fill="#d6322b", weight=700, anchor="middle"))
    p.append(text(260, 99, "a prensa.", size=9.2, fill=C["ink"], family=F_SERIF))

    # Line 3: insert caret + pill above + note tinted range
    p.append(text(42, 133, "Cada pliego ", size=9.2, fill=C["ink"], family=F_SERIF))
    # Insert wedge at x=100
    p.append('  <polygon points="100,134 95.5,141 104.5,141" fill="#1f8a4c"/>')
    p.append(rect(80, 111, 44, 13, fill=C["white"], stroke="#1f8a4c", sw=0.9, rx=2.5))
    p.append(text(102, 120.2, "final", size=7.3, fill="#1f8a4c", weight=700, anchor="middle"))
    p.append(text(105, 133, "conserva ", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(rect(152, 122, 102, 15, fill="#8a55d6", opacity="0.18", rx=2))
    p.append(text(154, 133, "sus marcas vivas", size=9.2, fill=C["ink"], family=F_SERIF))
    # Dashed leader from note range to flag in outer margin
    p.append(line(254, 129.5, 382, 129.5, stroke="#8a55d6", sw=1.1, dash="3 2.5"))

    # Line 4: box around span + second stacked note
    p.append(text(42, 166, "incluso tras ", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(rect(103, 154, 88, 16, fill="none", stroke="#2f6fd6", sw=1.2, rx=2))
    p.append(text(107, 166, "nuevas revisiones", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(text(196, 166, "del ", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(rect(215, 155, 62, 15, fill="#8a55d6", opacity="0.18", rx=2))
    p.append(text(217, 166, "manuscrito.", size=9.2, fill=C["ink"], family=F_SERIF))
    p.append(line(277, 162.5, 382, 162.5, stroke="#8a55d6", sw=1.1, dash="3 2.5"))

    # Margin flags (auto-stacked without collision)
    p.append(rect(384, 119, 48, 20, fill="#8a55d6", rx=4))
    p.append(text(408, 132.2, "Nota 1", size=7.8, fill=C["white"], weight=700, anchor="middle"))
    p.append(rect(384, 152, 48, 20, fill="#8a55d6", rx=4))
    p.append(text(408, 165.2, "Nota 2", size=7.8, fill=C["white"], weight=700, anchor="middle"))
    p.append(text(408, 60, "Margen", size=7.3, fill=C["muted"], weight=600, anchor="middle"))
    p.append(text(408, 70, "exterior", size=7.3, fill=C["muted"], anchor="middle"))

    # Right: Legend of all 7 kinds
    p.append(rect(456, 34, 206, 166, fill=C["panel"], stroke=C["rule"], sw=0.9, rx=6))
    p.append(text(468, 51, "Colores por defecto (contraste >= 3:1)", size=7.8, fill=C["indigo"], weight=700))
    kinds = [
        ("highlight", "#c08300", "Velo translúcido (0,35)"),
        ("underline", "#2f6fd6", "Trazo bajo línea de base"),
        ("strike", "#d6322b", "Tachado al centro óptico"),
        ("replace", "#d6322b", "Tachado + pastilla arriba"),
        ("insert", "#1f8a4c", "Cuña inferior + texto"),
        ("note", "#8a55d6", "Tinte + banderín al margen"),
        ("box", "#2f6fd6", "Contorno rectangular"),
    ]
    for i, (k, hx, desc) in enumerate(kinds):
        yy = 61 + i * 19.5
        p.append(rect(468, yy, 9, 9, fill=hx, rx=2))
        p.append(text(483, yy + 7.8, k, size=7.8, fill=C["ink"], weight=700, family=F_MONO))
        p.append(text(652, yy + 7.8, desc, size=7.2, fill=C["muted"], anchor="end"))

    return svg_wrap(680, 214, "Espécimen visual de los siete tipos de marca de layoutAnnotations sobre una página maquetada", "\n".join(p))


# ---------------------------------------------------------------------------
# 22. Parte V — Ciclo de edición en página y maquetación por adelantado
# ---------------------------------------------------------------------------
def build_dev_editing_loop() -> str:
    p = [rect(0, 0, 680, 208, fill=C["white"], stroke=C["rule"], sw=1, rx=8)]
    p.append(text(18, 22, "EDICIÓN EN PÁGINA: VÍA RÁPIDA POR ADELANTADO Y COMPOSICIÓN EN WORKER", size=8.4, fill=C["indigo"], weight=700, tracking=1.0))

    # Step 1: User keystroke
    p.append(rect(18, 68, 122, 74, fill=C["indigo_soft"], stroke=C["indigo_mid"], sw=1.1, rx=6))
    p.append(text(79, 89, "1 · Pulsación", size=8.8, fill=C["indigo"], weight=700, anchor="middle"))
    p.append(text(79, 104, "Evento edit del visor", size=7.5, fill=C["ink"], anchor="middle"))
    p.append(text(79, 118, "rango + texto / IME", size=7.3, fill=C["muted"], family=F_MONO, anchor="middle"))
    p.append(text(79, 132, "editing: true", size=7.3, fill=C["indigo"], weight=600, family=F_MONO, anchor="middle"))

    p.append(arrow_h(142, 105, 170, color=C["indigo"], sw=1.7))

    # Step 2: applyEdit + history
    p.append(rect(174, 68, 134, 74, fill=C["panel"], stroke=C["rule_strong"], sw=1, rx=6))
    p.append(text(241, 89, "2 · applyEdit()", size=8.8, fill=C["ink"], weight=700, family=F_MONO, anchor="middle"))
    p.append(text(241, 104, "Actualiza Markdown", size=7.5, fill=C["ink"], anchor="middle"))
    p.append(text(241, 117, "Escapa sintaxis +", size=7.3, fill=C["muted"], anchor="middle"))
    p.append(text(241, 130, "createHistory() + map", size=7.3, fill=C["indigo"], weight=600, family=F_MONO, anchor="middle"))

    # Upper branch: Fast path (Layout Ahead)
    p.append('  <path d="M308 90 C328 90 328 62 346 62" fill="none" stroke="#1f7a6d" stroke-width="1.7"/>')
    p.append('  <polygon points="350,62 343,58.5 343,65.5" fill="#1f7a6d"/>')
    p.append(rect(352, 36, 168, 54, fill=C["teal_soft"], stroke=C["teal_mid"], sw=1.1, rx=6))
    p.append(text(364, 53, "Vía rápida · Layout Ahead", size=8.4, fill=C["teal"], weight=700))
    p.append(text(364, 67, "Previsión local del párrafo", size=7.5, fill=C["ink"]))
    p.append(pill(364, 72, 114, 13, "8,3 ms mediana (194/200)", C["teal"], C["white"], size=6.9))

    # Lower branch: Worker full composition
    p.append('  <path d="M308 120 C328 120 328 148 346 148" fill="none" stroke="#2b4acb" stroke-width="1.7"/>')
    p.append('  <polygon points="350,148 343,144.5 343,151.5" fill="#2b4acb"/>')
    p.append(rect(352, 120, 168, 56, fill=C["blue_soft"], stroke=C["blue_mid"], sw=1.1, rx=6))
    p.append(text(364, 137, "Web Worker · tapesKey", size=8.4, fill=C["blue"], weight=700))
    p.append(text(364, 151, "Compone el capítulo completo", size=7.5, fill=C["ink"]))
    p.append(text(364, 165, "Reutiliza páginas intactas", size=7.2, fill=C["blue"], weight=600))

    # Merge into Step 4: setDocument atomic repaint
    p.append('  <path d="M520 62 C536 62 536 92 548 92" fill="none" stroke="#1f7a6d" stroke-width="1.5"/>')
    p.append('  <path d="M520 148 C536 148 536 118 548 118" fill="none" stroke="#2b4acb" stroke-width="1.5"/>')
    p.append(arrow_h(538, 105, 554, color=C["ink"], sw=1.6))

    p.append(rect(556, 62, 108, 86, fill=C["gold_soft"], stroke=C["gold_mid"], sw=1.1, rx=6))
    p.append(text(610, 82, "3 · Pantalla", size=8.6, fill=C["gold"], weight=700, anchor="middle"))
    p.append(text(610, 97, "setDocument()", size=7.8, fill=C["ink"], weight=700, family=F_MONO, anchor="middle"))
    p.append(text(610, 111, "Repintado parcial", size=7.4, fill=C["ink"], anchor="middle"))
    p.append(text(610, 124, "o intercambio sin", size=7.4, fill=C["muted"], anchor="middle"))
    p.append(text(610, 136, "parpadeos (1,1 ms)", size=7.4, fill=C["gold"], weight=700, anchor="middle"))

    # Footer note
    p.append(text(18, 194, "Regla de oro: guarda datos en el evento change, pero actualiza tu interfaz DOM solo en el evento layout.", size=7.6, fill=C["muted"], italic=True))

    return svg_wrap(680, 208, "Ciclo completo de edición en página con previsión local por adelantado y composición en Web Worker", "\n".join(p))


# ---------------------------------------------------------------------------
# 23. Parte V — Servidor headless (Node/Skia/CLI) y ventana pintada en memoria
# ---------------------------------------------------------------------------
def build_dev_server_prod() -> str:
    p = [rect(0, 0, 680, 216, fill=C["white"], stroke=C["rule"], sw=1, rx=8)]
    p.append(text(18, 22, "POSTEXT EN SERVIDOR (NODE / CLI) Y VENTANA DE MEMORIA EN PRODUCCIÓN", size=8.4, fill=C["indigo"], weight=700, tracking=1.0))

    # Left: Headless Node / CLI pipeline
    p.append(rect(18, 34, 316, 166, fill=C["panel"], stroke=C["rule_strong"], sw=0.9, rx=6))
    p.append(text(30, 52, "1 · Ejecución en servidor y CI/CD", size=9.0, fill=C["indigo"], weight=700))

    p.append(rect(30, 62, 138, 54, fill=C["white"], stroke=C["indigo_mid"], sw=0.9, rx=5))
    p.append(text(39, 77, "Node · Bun · Deno", size=8.1, fill=C["indigo"], weight=700))
    p.append(text(39, 90, "@napi-rs/canvas (Skia)", size=7.3, fill=C["ink"], family=F_MONO))
    p.append(text(39, 104, "DISABLE_SYSTEM_FONTS", size=6.9, fill=C["muted"], family=F_MONO))

    p.append(rect(30, 126, 138, 62, fill=C["white"], stroke=C["rule"], sw=0.9, rx=5))
    p.append(text(39, 141, "CLI + SDKs oficiales", size=8.1, fill=C["ink"], weight=700))
    p.append(text(39, 155, "postext check --strict", size=7.2, fill=C["vermilion"], weight=600, family=F_MONO))
    p.append(text(39, 169, "Python (pip) · Rust", size=7.3, fill=C["muted"]))
    p.append(text(39, 181, "postext join (unión)", size=7.2, fill=C["muted"], family=F_MONO))

    p.append(arrow_h(170, 89, 198, color=C["indigo"], sw=1.5))
    p.append(arrow_h(170, 156, 198, color=C["teal"], sw=1.5))

    outs = [
        ("PNG con marcas", "paintAnnotations()", C["gold_soft"], C["gold"]),
        ("Informe HTML/SVG", "annotationsSvg()", C["teal_soft"], C["teal"]),
        ("PDF/X · EPUB · IDML", "postext-pdf / build", C["blue_soft"], C["blue"]),
        ("Bloqueo CI (JSON)", "Código salida != 0", C["vermilion_soft"], C["vermilion"]),
    ]
    for i, (t1, t2, bg, fg) in enumerate(outs):
        yy = 62 + i * 32.5
        p.append(rect(202, yy, 120, 27.5, fill=bg, rx=4))
        p.append(text(210, yy + 12, t1, size=7.7, fill=fg, weight=700))
        p.append(text(210, yy + 22.5, t2, size=6.9, fill=C["muted"], family=F_MONO))

    # Right: Browser painted window (overscan)
    p.append(rect(348, 34, 314, 166, fill=C["panel_warm"], stroke=C["rule_strong"], sw=0.9, rx=6))
    p.append(text(360, 52, "2 · Ventana pintada en el visor (overscan = 2)", size=9.0, fill=C["ink"], weight=700))
    p.append(text(360, 66, "Un libro de 600 páginas solo mantiene 6 páginas con canvas:", size=7.6, fill=C["muted"]))

    # Draw 8 mini page slots showing freed / overscan / visible / overscan / freed
    slots = [
        ("p. 12", "libre", C["white"], C["rule"], C["muted"]),
        ("p. 13", "marg.", C["blue_soft"], C["blue_mid"], C["blue"]),
        ("p. 14", "marg.", C["blue_soft"], C["blue_mid"], C["blue"]),
        ("p. 15", "vista", C["indigo"], C["indigo"], C["white"]),
        ("p. 16", "vista", C["indigo"], C["indigo"], C["white"]),
        ("p. 17", "marg.", C["blue_soft"], C["blue_mid"], C["blue"]),
        ("p. 18", "marg.", C["blue_soft"], C["blue_mid"], C["blue"]),
        ("p. 19", "libre", C["white"], C["rule"], C["muted"]),
    ]
    for i, (pg, st, bg, bdr, fg) in enumerate(slots):
        xx = 360 + i * 36.5
        p.append(rect(xx, 78, 32, 46, fill=bg, stroke=bdr, sw=1.1, rx=3))
        p.append(text(xx + 16, 98, pg, size=7.2, fill=fg, weight=700, anchor="middle"))
        p.append(text(xx + 16, 112, st, size=6.6, fill=fg, anchor="middle"))

    # Bracket labels below slots
    p.append(rect(360, 134, 290, 54, fill=C["white"], stroke=C["rule"], sw=0.8, rx=4))
    p.append(text(370, 149, "2 canvas / página (contenido + marcas) · 4 bytes/px físico", size=7.5, fill=C["ink"], weight=600))
    p.append(text(370, 163, "Al salir de la ventana: canvas -> 0x0 y desmontaje de capas", size=7.3, fill=C["muted"]))
    p.append(text(370, 177, "Caché compartida de imágenes: 256 MB · clearResourceImages()", size=7.2, fill=C["indigo"], family=F_MONO))

    return svg_wrap(680, 216, "Ejecución de Postext en servidor con Node, Skia y CLI, y gestión de memoria por ventana pintada en el visor", "\n".join(p))


GENERATORS = {
    "web-vs-editorial.svg": build_web_vs_editorial,
    "pipeline-architecture.svg": build_pipeline_architecture,
    "measurement-speed.svg": build_measurement_speed,
    "convergence-loop.svg": build_convergence_loop,
    "markdown-to-page.svg": build_markdown_to_page,
    "knuth-plass-comparison.svg": build_knuth_plass,
    "widow-orphan-runt.svg": build_widow_orphan_runt,
    "page-geometry-spread.svg": build_page_geometry,
    "column-structures.svg": build_column_structures,
    "baseline-and-balance.svg": build_baseline_and_balance,
    "float-placement-safezone.svg": build_float_placement,
    "book-anatomy-editions.svg": build_book_anatomy_editions,
    "composed-template-flow.svg": build_composed_template_flow,
    "overflow-cascade.svg": build_overflow_cascade,
    "sandbox-ui.svg": build_sandbox_ui,
    "epub-renditions.svg": build_epub_renditions,
    "print-cover-imposition.svg": build_print_cover_sheet,
    "bundle-ecosystem.svg": build_bundle_ecosystem,
    "dev-integration-arch.svg": build_dev_integration_arch,
    "dev-geometry-anchors.svg": build_dev_geometry_anchors,
    "dev-annotation-marks.svg": build_dev_annotation_marks,
    "dev-editing-loop.svg": build_dev_editing_loop,
    "dev-server-prod.svg": build_dev_server_prod,
}


def generate_for_locale(locale: str):
    global _ACTIVE_MAP, _ACTIVE_LOCALE
    _ACTIVE_LOCALE = locale
    if locale == "es":
        _ACTIVE_MAP = {}
    else:
        map_file = I18N_DIR / f"svg_{locale}.json"
        _ACTIVE_MAP = json.loads(map_file.read_text(encoding="utf-8")) if map_file.exists() else {}
    out_dir = OUT / locale
    out_dir.mkdir(parents=True, exist_ok=True)
    for filename, fn in GENERATORS.items():
        path = out_dir / filename
        path.write_text(fn(), encoding="utf-8")
    print(f"[{locale}] wrote {len(GENERATORS)} SVGs to {out_dir}")


def main():
    global _RECORDING, _RECORDED
    ap = argparse.ArgumentParser()
    ap.add_argument("--locale", default="es")
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--extract", action="store_true")
    args = ap.parse_args()

    if args.extract:
        _RECORDING = True
        _RECORDED = []
        for fn in GENERATORS.values():
            fn()
        _RECORDING = False
        tpl = I18N_DIR / "svg_es_template.json"
        tpl.write_text(json.dumps({s: s for s in _RECORDED}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"Extracted {len(_RECORDED)} runtime SVG strings to {tpl}")
        return

    if args.all:
        generate_for_locale("es")
        for f in sorted(I18N_DIR.glob("svg_*.json")):
            if f.name == "svg_es_template.json":
                continue
            loc = f.stem.replace("svg_", "")
            generate_for_locale(loc)
    else:
        generate_for_locale(args.locale)


if __name__ == "__main__":
    main()
