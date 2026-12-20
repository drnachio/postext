// Optional desktop validation only. Run on a new directory of trusted
// test IDML files. Never export the user's existing documents or settings.
(function (dir) {
    var inputs = Folder(dir + "/input").getFiles("*.idml");
    var out = Folder(dir + "/roundtrip");
    if (!inputs.length || out.exists || !out.create()) throw Error("Need input files and a new output directory");
    inputs.sort(function (a, b) { return a.name < b.name ? -1 : a.name === b.name ? 0 : 1; });
    var log = File(dir + "/report.tsv");
    if (log.exists || !log.open("w")) throw Error("Need a new report");
    var previous = app.scriptPreferences.userInteractionLevel;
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
            doc.close(SaveOptions.NO);
            doc = null;
            copy = app.open(target, false);
            var reopened = inspect(copy);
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
        app.scriptPreferences.userInteractionLevel = UserInteractionLevels.NEVER_INTERACT;
        log.writeln("InDesign\t" + app.version);
        var columns = "pages\tstories\tcharacters\tframes\ttables\tlinks\tgraphics\toversetStories\toversetCells\tmissingFonts";
        log.writeln("file\t" + columns + "\t" + columns);
        for (var n = 0; n < inputs.length; ++n) equal += check(inputs[n]);
    } finally {
        app.scriptPreferences.userInteractionLevel = previous;
        log.close();
    }
    return equal + " stable count vectors across " + inputs.length + " documents";
})(arguments[0]);
