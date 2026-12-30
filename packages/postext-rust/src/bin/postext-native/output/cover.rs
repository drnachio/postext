//! `postext-native cover`: the print cover of a version of a book.
use super::{file, pdf, preview, settings};
use crate::{
    Args, Failure, Report, Result,
    input::{self, Book},
};
use postext::engine::{
    CancellationToken, ExportOptions, Format, Snapshot,
    cover::{Cover, Panel, SheetKind},
};
use serde_json::json;
use std::path::Path;

/// Long side in pixels of the front cover in an EPUB.
const FRONT: f64 = 1600.;

fn kind(args: &Args) -> Result<(&str, SheetKind)> {
    let name = args.get("sheet").unwrap_or("cover");
    let kind = match name {
        "cover" => SheetKind::Cover,
        "jacket" => SheetKind::Jacket,
        "endpaper-front" => SheetKind::EndpaperFront,
        "endpaper-back" => SheetKind::EndpaperBack,
        _ => return Err(Failure::usage("--sheet takes cover, jacket, endpaper-front or endpaper-back")),
    };
    Ok((name, kind))
}

/// A sheet and its composed page.
fn compose(view: &Snapshot, version: Option<&str>, kind: SheetKind, args: &Args) -> Result<(Cover, Snapshot)> {
    let cover = view.cover(version, kind)?;
    let sheet = input::composed(args, cover.document.clone(), &mut Report::new(&args.command))?;
    Ok((cover, sheet))
}

fn panel(cover: &Cover, sheet: &Snapshot, name: &str, dpi: f64) -> Result<ExportOptions> {
    let mut options = ExportOptions::default();
    if name != "sheet" {
        let zone = cover.sheet.zones.iter().find(|zone| zone.panel.name() == name).ok_or_else(|| {
            let names: Vec<_> = cover.sheet.zones.iter().map(|zone| zone.panel.name()).collect();
            Failure::usage(format!(
                "The sheet has no {name:?} zone (it has {}, or sheet for the whole)",
                names.join(", ")
            ))
        })?;
        options.region = cover.picture(sheet, zone.rect, dpi);
    }
    Ok(options)
}

pub fn publish(book: &Book, view: &Snapshot, args: &Args, report: &mut Report) -> Result<()> {
    let (name, kind) = kind(args)?;
    let (cover, sheet) = compose(view, args.get("print-version"), kind, args)?;
    for notice in &cover.notices {
        let kind = format!("cover.{}", notice.kind);
        report.warn(json!({"kind": kind, "severity": "warning", "message": notice.to_string()}));
    }
    report.diagnostics(sheet.diagnostics());
    let size = &cover.sheet;
    report.data["cover"] = json!({"version": cover.sheets.version, "sheet": name, "widthMm": size.width,
        "heightMm": size.height, "spineMm": size.spine});
    let default = format!("{}-cover.pdf", book.base);
    let path = Path::new(args.get("out").unwrap_or(&default));
    let extension = input::ext(path);
    let picture = matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg");
    let cancel = CancellationToken::new();
    if !picture && args.get("format").is_none() {
        let mut options = settings(args)?;
        pdf::configure(&mut options, args)?;
        let out = sheet.export_with(Format::Pdf, &options, &cancel, |_| {})?;
        report.diagnostics(&out.diagnostics);
        file(args, report, path, "pdf", &out.bytes, Some(1))?;
        if args.flag("validate") {
            super::validate::pdf(&out.bytes, &options.pdf.resolved_conformance(&sheet)?, report)?;
        }
        return Ok(());
    }
    let format = match args.get("format").unwrap_or(&extension).to_ascii_lowercase().as_str() {
        "png" => Format::Png,
        "svg" => Format::Svg,
        "jpg" | "jpeg" => Format::Jpeg,
        "webp" => Format::WebP,
        _ => return Err(Failure::usage("Choose png, jpeg, webp or svg")),
    };
    let own = settings(args)?;
    preview(format, &own)?;
    let edge = args.flag("bleed-guide");
    let bytes = if args.flag("guides") || edge {
        if format == Format::Svg {
            return Err(Failure::usage("A proof with its guides is a png, jpeg or webp picture"));
        }
        cover.proof(&sheet, &own, edge, &cancel)?.encode(format, own.quality)?
    } else {
        let options = panel(&cover, &sheet, args.get("zone").unwrap_or("front"), own.dpi)?;
        let options = ExportOptions { dpi: own.dpi, quality: own.quality, print_preview: own.print_preview, ..options };
        sheet.export_with(format, &options, &cancel, |_| {})?.bytes
    };
    file(args, report, path, "image", &bytes, None)
}

/// The front of the print cover of a book for its EPUB, or its thumbnail.
pub(super) fn front(book: &Book, view: &Snapshot, args: &Args, report: &mut Report) -> Option<Vec<u8>> {
    let versions = &view.document().config()["production"]["versions"];
    if versions.as_array().is_some_and(|versions| !versions.is_empty()) {
        let paint = || -> Result<Option<Vec<u8>>> {
            let (cover, sheet) = compose(view, None, SheetKind::Cover, args)?;
            let Some(front) = cover.sheet.zone(Panel::Front) else { return Ok(None) };
            let dpi = FRONT * 25.4 / front.rect.width.max(front.rect.height);
            let region = cover.picture(&sheet, front.rect, dpi);
            let options = ExportOptions { dpi, region, quality: 90, ..ExportOptions::default() };
            Ok(Some(sheet.export_with(Format::Jpeg, &options, &CancellationToken::new(), |_| {})?.bytes))
        };
        match paint() {
            Ok(Some(front)) => return Some(front),
            Ok(None) => (),
            Err(error) => {
                let message = format!("the print cover was not painted: {}", error.message);
                report.warn(json!({"kind": "epub.cover", "severity": "info", "message": message}));
            }
        }
    }
    let name = book.doc.manifest()["thumbnail"].as_str()?;
    book.doc.file(name).ok().map(|bytes| bytes.to_vec())
}
