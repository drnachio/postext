// Optional desktop validation only. Run on a new directory of trusted
// test IDML files. Never export the user's existing documents or settings.
(function (dir, mode) {
    // The export-only classroom probe leaves even script preferences alone.
    var classroom = mode === "classroom";
    var proofs = classroom || mode === "proof";
    var inputs = Folder(dir + "/input").getFiles("*.idml");
    var out = Folder(dir + "/roundtrip");
    if (!inputs.length || out.exists || !out.create()) throw Error("Need input files and a new output directory");
    inputs.sort(function (a, b) { return a.name < b.name ? -1 : a.name === b.name ? 0 : 1; });
    var log = File(dir + "/report.tsv");
    log.encoding = "UTF-8";
    if (log.exists || !log.open("w")) throw Error("Need a new report");
    var previous = classroom ? null : app.scriptPreferences.userInteractionLevel;
    function stageFonts() {
        var source = Folder(dir + "/input/Document fonts");
        if (!source.exists) return;
        var target = Folder(out.fsName + "/Document fonts"), files = source.getFiles();
        if (!target.create()) throw Error("Cannot stage the document fonts");
        for (var j = 0; j < files.length; ++j) {
            var f = files[j];
            if (f instanceof File && !f.alias && /\.(otf|ttf)$/i.test(f.name) && !f.copy(target.fsName + "/" + f.name)) {
                throw Error("Cannot stage " + f.name);
            }
        }
    }
    function field(x, key) {
        try {
            var v = x[key];
            return String(v === undefined || v === null ? "" : v).replace(/[\n\r\t]/g, " ");
        } catch (e) { return ""; }
    }
    function classroomFonts() {
        var families = ["Source Serif 4", "Source Sans 3"], names = ["Regular", "Bold", "SemiBold"];
        for (var i = 0; i < families.length; ++i) {
            for (var j = 0; j < names.length; ++j) {
                var name = families[i] + "\t" + names[j], face = app.fonts.itemByName(name);
                log.writeln("pre\t" + name + "\t" + (face.isValid
                    ? [field(face, "status"), field(face, "fontType"), field(face, "postscriptName")].join("\t")
                    : "unavailable"));
            }
        }
    }
    // The exported IDML already exists. Never save a probe edit to it or to the input.
    function proof(doc, name) {
        var base = out.fsName + "/" + name, info = File(base + ".tsv");
        info.encoding = "UTF-8";
        if (info.exists || !info.open("w")) throw Error("Need a new proof file");
        try {
            var i, j, s, p, f, edit, item, swapped = 0;
            for (i = 0; i < doc.fonts.length; ++i) {
                f = doc.fonts[i];
                info.writeln(["font", field(f, "postscriptName"), field(f, "status"), field(f, "fontType")].join("\t"));
            }
            for (i = 0; i < doc.stories.length; ++i) {
                s = doc.stories[i];
                if (!s.characters.length) continue;
                if (!edit) edit = s;
                p = s.paragraphs[0];
                info.writeln(["story", i, field(s.storyPreferences, "storyDirection"), field(p, "paragraphDirection"),
                    field(p, "composer"), field(p, "kinsokuSet"), s.lines.length, s.overflows].join("\t"));
                for (j = 0; j < s.lines.length; ++j) {
                    var line = s.lines[j];
                    info.writeln(["line", i, j, field(line, "contents")].join("\t"));
                }
            }
            var preset = app.pdfExportPresets.itemByName("[High Quality Print]");
            if (!preset.isValid) preset = app.pdfExportPresets.itemByName("[Impresión de alta calidad]");
            if (!preset.isValid) preset = app.pdfExportPresets[0];
            info.writeln("preset\t" + field(preset, "name"));
            doc.exportFile(ExportFormat.PDF_TYPE, File(base + ".pdf"), false, preset);
            // The classroom control has exactly two conditions on the same axis.
            if (doc.conditions.length === 2) {
                for (i = 0; i < 2; ++i) {
                    item = doc.conditions[i];
                    if (/^audience: /i.test(item.name)) ++swapped;
                }
                if (swapped === 2) {
                    for (i = 0; i < 2; ++i) doc.conditions[i].visible = !doc.conditions[i].visible;
                    info.writeln("switch\t" + inspect(doc));
                    doc.exportFile(ExportFormat.PDF_TYPE, File(base + ".switched.pdf"), false, preset);
                }
            }
            if (classroom) return;
            if (!edit) throw Error("No story to edit");
            var before = edit.characters.length;
            edit.insertionPoints[-1].contents = "X";
            doc.recompose();
            info.writeln("edit\t" + before + "\t" + edit.characters.length);
            if (edit.characters.length !== before + 1) throw Error("Edit did not add one character");
        } finally { info.close(); }
    }
    function inspect(d) {
        d.recompose();
        var stories = d.stories, excess = 0, tables = 0, cells = 0, text = 0, i, j, k;
        for (i = 0; i < stories.length; ++i) {
            var s = stories[i];
            text += s.characters.length;
            if (s.overflows) excess++;
            tables += s.tables.length;
            for (j = 0; j < s.tables.length; ++j) {
                var flags = s.tables[j].cells.everyItem().overflows;
                for (k = 0; k < flags.length; ++k) if (flags[k]) cells++;
            }
        }
        var absent = 0;
        for (i = 0; i < d.fonts.length; ++i) if (d.fonts[i].status !== FontStatus.INSTALLED) absent++;
        return [d.pages.length, stories.length, text, d.textFrames.length, tables, d.hyperlinks.length,
            d.allGraphics.length, excess, cells, absent].join("\t");
    }
    function check(path) {
        var doc, copy, target = File(out.fsName + "/" + path.name);
        try {
            doc = app.open(path, false);
            var original = inspect(doc);
            doc.exportFile(ExportFormat.INDESIGN_MARKUP, target, false);
            if (proofs) proof(doc, path.name + ".first");
            doc.close(SaveOptions.NO);
            doc = null;
            copy = app.open(target, false);
            var reopened = inspect(copy);
            if (proofs) proof(copy, path.name + ".second");
            log.writeln(path.name + "\t" + original + "\t" + reopened);
            return original === reopened ? 1 : 0;
        } catch (e) {
            log.writeln(path.name + "\tERROR\t" + e.number + "\t" + String(e).replace(/[\n\r\t]/g, " "));
            return 0;
        } finally {
            if (doc && doc.isValid) doc.close(SaveOptions.NO);
            if (copy && copy.isValid) copy.close(SaveOptions.NO);
        }
    }
    var equal = 0;
    try {
        if (!classroom) app.scriptPreferences.userInteractionLevel = UserInteractionLevels.NEVER_INTERACT;
        if (proofs) stageFonts();
        log.writeln("InDesign\t" + app.version);
        if (classroom) classroomFonts();
        var columns = "pages\tstories\tcharacters\tframes\ttables\tlinks\tgraphics\toversetStories\toversetCells\tmissingFonts";
        log.writeln("file\t" + columns + "\t" + columns);
        for (var n = 0; n < inputs.length; ++n) equal += check(inputs[n]);
    } finally {
        if (!classroom) app.scriptPreferences.userInteractionLevel = previous;
        log.close();
    }
    return equal + " stable count vectors across " + inputs.length + " documents";
})(arguments[0], arguments.length > 1 ? arguments[1] : "");
