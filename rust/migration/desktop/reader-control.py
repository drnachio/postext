#!/usr/bin/env python3
"""Make a tagged table outside Postext for the Linux reader check (#2832).

Requires Pycairo and the DejaVu Sans font in the test environment.
The control exercises text retrieval. It makes no PDF/UA claim.
"""
import argparse
from pathlib import Path

import cairo


def render(stream):
    pdf = cairo.PDFSurface(stream, 420, 516)
    pdf.set_metadata(cairo.PDF_METADATA_TITLE, "Reader control")
    context = cairo.Context(pdf)

    def row(x, y, label, tag="P"):
        context.tag_begin(tag, "")
        context.move_to(x, y)
        context.show_text(label)
        context.tag_end(tag)

    context.tag_begin("Document", "")
    context.select_font_face("DejaVu Sans")
    context.set_font_size(20)
    row(30, 40, "Reader control", "H1")
    context.set_font_size(14)
    row(30, 82, "The lamp lights the square.")
    row(30, 104, "Read the invoice in this paragraph.")
    context.tag_begin("Table", "")
    table = [("Item", "Count"), ("Épreuves", "42"), ("Abricot", "18")]
    for index, pair in enumerate(table):
        context.tag_begin("TR", "")
        for x, label in zip((30, 155), pair, strict=True):
            row(x, 165 + 27 * index, label, "TH" if index == 0 else "TD")
        context.tag_end("TR")
    context.tag_end("Table")
    row(30, 266, "One more line for the reader.")
    context.show_page()
    row(30, 45, "Next sheet", "H2")
    row(30, 94, "The bell rings twice.")
    context.tag_end("Document")
    context.show_page()
    pdf.finish()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    with parser.parse_args().output.open("xb") as target:
        render(target)
