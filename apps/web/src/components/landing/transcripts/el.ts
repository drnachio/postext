// The Greek transcript of each narrated video, block by block. Greek has no
// cut of its own and plays the English one, so the times and the on-screen
// text follow the English cut.
import type { TranscriptBlock, TranscriptVideo } from "../transcripts";

export const TRANSCRIPTS_EL: Record<TranscriptVideo, TranscriptBlock[]> = {
  showreel: [
    {
      time: "0:00",
      scene: "Μια σκούρα κάρτα γράφει «MAINZ · 1455» πάνω από μια λεπτή χρυσή γραμμή. Πίσω από τον τίτλο «For five centuries, print learned to set a page.», η χρονιά μετρά από το 1455 ως το 2026 σε τεράστια περιγραμμένα ψηφία, και γύρω της προσγειώνονται τυπογραφικοί όροι: «Justification», «Kerning», «Widows, orphans», «Balanced columns», «Leading», «Baseline grid», «hy·phen·a·tion», «Measure», «Floats», «Running heads», «Rivers». Η κάμερα βουτά μέσα στην τελική τελεία, που πλημμυρίζει την οθόνη με χρυσό.",
      narration: "Επί πέντε αιώνες, η τυπογραφία έμαθε πώς στοιχειοθετείται μια σελίδα.",
    },
    {
      time: "0:05",
      scene: "Τίτλος: «The web learned to lay out interfaces. It never learned to set a page.» Ένα παράθυρο προγράμματος περιήγησης στο example.com/longform/article δείχνει ένα άρθρο σε τρεις στήλες με πλήρη στοίχιση, «Why the web can’t set a page»· κόκκινες ετικέτες επισημαίνουν διαδρόμους λευκού, μια χήρα γραμμή, μια ορφανή γραμμή, μια εικόνα που πέφτει πάνω στο κείμενο και μια ανισόρροπη τελευταία στήλη. Δίπλα, ένα πλαίσιο κώδικα γράφει «column-count: 3;», μετά «…and little else.» και έναν διαγραμμένο κατάλογο με τα ίδια πέντε σφάλματα. Το παράθυρο παρουσιάζει παράσιτα και καταρρέει.",
      narration: "Ο ιστός έμαθε να διατάσσει διεπαφές. Σελίδες ποτέ. Γι’ αυτό το εκτενές κείμενο εξακολουθεί να σπάει: διάδρομοι λευκού, χήρες, ορφανές, συγκρούσεις.",
    },
    {
      time: "0:18",
      scene: "Μετά από μια λευκή λάμψη και ένα πέρασμα από μπλε, χρυσές και κόκκινες λωρίδες, το λογότυπο και το όνομα του Postext ανεβαίνουν στη θέση τους με το σύνθημα «The programmable typesetter for the web». Από κάτω: «OPEN SOURCE · MIT LICENCE · v1.7.0 · RUNS IN YOUR BROWSER».",
      narration: "Γνωρίστε το Postext: τον προγραμματιζόμενο στοιχειοθέτη για τον ιστό.",
    },
    {
      time: "0:24",
      scene: "Ενότητα 01 από 07, «Content in»: «Markdown says what things are.» Ένα αρχείο Markdown, το 03-why-postext.md, γράφεται μόνο του: μια οδηγία μέρους, η επικεφαλίδα «Why Postext» με ένα εισαγωγικό κείμενο, μια παράγραφος που παραπέμπει στην εικόνα fig-flow με :ref, μια γραμμή ::resource και ένα μπλοκ :::callout. Δίπλα, το config.ts καλεί το buildDocument με διάταξη δύο στηλών, κυρίως κείμενο σε πλήρη στοίχιση και συλλαβισμό για en-us, κάτω από τη φράση «Configuration decides how they look. Nothing about layout lives in the text.»",
      narration: "Γράφετε σημασιολογικό Markdown, που λέει τι είναι το καθετί. Μια διαμόρφωση αποφασίζει πώς φαίνεται.",
    },
    {
      time: "0:32",
      scene: "Ενότητα 02, «Pretext measures»: «Measured without touching the DOM.» Μια επικεφαλίδα, μια παράγραφος και ένα πλαίσιο σαρώνονται ένα ένα, και γραμμές διαστάσεων δίνουν το ύψος τους σε τυπογραφικές στιγμές (pt)· ένα πάνελ κώδικα δείχνει τα prepare(text, '25px Lora') και layout(prepared, width, 38), που επιστρέφουν ένα ύψος και έναν αριθμό γραμμών. Δύο μπάρες τρέχουν σε 10.000 παραγράφους: η «Browser reflow · DOM» μόλις που κινείται, ενώ η «Pretext · canvas metrics + arithmetic» γεμίζει αμέσως, και ένας μετρητής ανεβαίνει στο 600× πάνω από τα «faster text measurement than the DOM, so a whole book reflows as you type» και «Powered by @chenglou/pretext».",
      narration: "Κάθε παράγραφος μετριέται χωρίς να αγγίζεται το DOM, έως και εξακόσιες φορές πιο γρήγορα, χάρη στο Pretext, τη βιβλιοθήκη που το έκανε δυνατό.",
    },
    {
      time: "0:42",
      scene: "Ενότητα 03, «Postext decides»: «Every line placed before a pixel is drawn.» Ένας δακτύλιος από επτά τμήματα φωτίζεται διαδοχικά, «Structure», «Measure», «Place», «Float», «Refine», «Balance» και «Rhythm», το καθένα με μια περιγραφή μιας γραμμής, ενώ δίπλα συναρμολογείται μια σελίδα δύο στηλών του οδηγού του Postext: μπλοκ με ετικέτες πετούν στις στήλες τους, μια εικόνα γλιστρά στη θέση της κάτω από τη σημείωση «:ref{id=\"fig-flow\"} → column foot», η ζώνη της εναρκτήριας σελίδας πέφτει στη θέση της, οι γραμμές εμφανίζονται, οι στήλες εξισώνονται και ένα πλέγμα γραμμών βάσης σαρώνει προς τα κάτω. Ο δακτύλιος κάνει τις επαναλήψεις 1 έως 3 και δείχνει «Settled in 3 iterations» με ένα σημάδι επιβεβαίωσης· ένα πλαίσιο δίνει το περίγραμμα και τη γραμμή βάσης μιας γραμμής.",
      narration: "Έπειτα αποφασίζει το Postext. Επτά περάσματα τοποθετούν κάθε γραμμή, μετακινούν κάθε εικόνα και εξισορροπούν κάθε στήλη, ξανά και ξανά, ώσπου να μη μετακινείται τίποτα.",
    },
    {
      time: "0:54",
      scene: "Ενότητα 04, «The virtual document»: «Change a word. Only what changed is set again.», με τη σημείωση «Like React’s virtual DOM, but for pages: the VDT, a virtual document tree.» Επτά σελίδες, από p. 7 έως p. 13, στέκονται σε σειρά· ένας δρομέας σημειώνει μια αλλαγή στη p. 11, η υπόλοιπη στήλη γίνεται χρυσή ως «DIRTY» και ένα κομμάτι περνά στη p. 12, που παίρνει σημάδι επιβεβαίωσης και «SETTLED», ενώ οι προηγούμενες σελίδες γράφουν «SKIPPED» και οι επόμενες «UNTOUCHED». Τρεις κουκκίδες διατυπώνουν τον κανόνα, και ένα πάνελ με τίτλο renderToHtmlIndexed() σημειώνει ως «PATCHED» τους κόμβους του δέντρου του εγγράφου που άλλαξαν.",
      narration: "Όλα ζουν σε ένα εικονικό έγγραφο, όπως το εικονικό DOM του React. Αλλάξτε μια λέξη, και στοιχειοθετείται ξανά μόνο ό,τι άλλαξε.",
    },
    {
      time: "1:03",
      scene: "«A long document? Only what’s on screen gets painted.» Μια στήλη από σελίδες βιβλίου κυλά μέσα από ένα χρυσό πλαίσιο με την ετικέτα «VIEWPORT», με περιθώριο 200 pixel πάνω και κάτω: οι σελίδες μέσα σχεδιάζονται ολόκληρες, οι σελίδες έξω είναι διακεκομμένα περιγράμματα. Ένας μεγάλος μετρητής δείχνει πόσες από τις 48 σελίδες ζωγραφίζονται εκείνη τη στιγμή («IntersectionObserver · +200 px»), δίπλα στο «Geometry: every page. Pixels: only what you see.»",
      narration: "Και σε ένα μεγάλο βιβλίο, ζωγραφίζονται μόνο οι σελίδες που βρίσκονται στην οθόνη.",
    },
    {
      time: "1:10",
      scene: "Ενότητα 05, «Knuth–Plass justification»: «Every way to break the paragraph. At once.» Αριστερά, μια παράγραφος για την αλλαγή γραμμής στοιχειοθετείται με την πρώτη λύση που χωρά, όπως το κάνει ένα πρόγραμμα περιήγησης, και οι πιο αραιές γραμμές της κοκκινίζουν. Από κάτω, κάθε λέξη γίνεται ένα σημείο πάνω σε μια ευθεία: κόκκινα τόξα σημειώνουν τις άπληστες αλλαγές, αχνά μπλε τόξα δοκιμάζουν κάθε εφικτή αλλαγή και μια χρυσή διαδρομή διαλέγει το καλύτερο σύνολο. Δεξιά, η εκδοχή Knuth–Plass έχει ομοιόμορφα διαστήματα, με την κακότητα κάθε γραμμής, τον τύπο «(1 + badness + penalty)²» και μικρότερο σύνολο ποινών.",
      narration: "Ένα πρόγραμμα περιήγησης αλλάζει γραμμές άπληστα, μία κάθε φορά. Το Postext χρησιμοποιεί τον Knuth–Plass, τον αλγόριθμο πίσω από το TeX. Ζυγίζει κάθε τρόπο να σπάσει ολόκληρη η παράγραφος και κρατά τον πιο ομοιόμορφο.",
    },
    {
      time: "1:24",
      scene: "Ενότητα 06, «One layout, five outputs»: «What you see is what goes to press.» Κάτω από τη γραμμή κώδικα const vdt = buildDocument(content, config); μια σελίδα χωρίζεται σε πέντε. Ο καμβάς (renderToCanvas(), «pixel-accurate bitmaps») παίρνει έναν μεγεθυντικό φακό πάνω στο πλέγμα των pixel του· η HTML (renderToHtml(), «selectable, resize-aware») παίρνει περίγραμμα σε κάθε μπλοκ και ετικέτες <h1>, <p>, <figure> κ.λπ.· το PDF (renderToPdf(), «print-ready, PDF/UA, CMYK») έχει τέσσερις χρωματικές πλάκες που γλιστρούν σε σύμπτωση, και μετά σημάδια κοπής και μια χρωματική μπάρα. Το EPUB 3 (renderToEpub(), «e-book, fixed or reflowable») δείχνει τη σελίδα σε έναν αναγνώστη ηλεκτρονικών βιβλίων με την ετικέτα «Fixed layout»· η οθόνη στενεύει στο μέγεθος ενός κινητού, το κείμενο ξαναρέει και η ετικέτα γίνεται «Reflowable». Το Folio (postext-folio, «a 3D book, pages that turn») ανοίγει τη σελίδα σε δισέλιδο και γυρίζει ένα φύλλο πάνω από τη ράχη.",
      narration: "Μία σελιδοποίηση, πέντε έξοδοι: καμβάς, HTML, PDF έτοιμο για εκτύπωση, EPUB 3, σταθερής διάταξης ή ρευστό, και ένα βιβλίο σε 3D. Ό,τι βλέπετε είναι αυτό που πηγαίνει στο πιεστήριο.",
    },
    {
      time: "1:41",
      scene: "Ενότητα 07, «Why an open standard»: «LaTeX set the bar for print. Publishing now lives on every screen, too.» Δύο κάρτες: το LaTeX, 1984, με Χ δίπλα στα «Built for the printed page», «Builds tied to one machine’s fonts & packages», «Compile, wait, repeat» και «No editorial layout on the responsive web»· το Postext, 2026, με σημάδια επιβεβαίωσης δίπλα στα «Web, print-ready PDF & EPUB 3 from one layout», «One portable .postext file carries it all», «Reflows live, as you type» και «Runs in any browser · zero servers · MIT». Η κάρτα του Postext φωτίζεται.",
      narration: "Το LaTeX έθεσε το πρότυπο για την εκτύπωση. Όμως η έκδοση σήμερα ζει σε κάθε οθόνη.",
    },
    {
      time: "1:48",
      scene: "Επιγραφή «One file, the whole book», τίτλος «An open standard for publishing, beyond where LaTeX reaches.» Ένα εικονίδιο αρχείου .postext σκάει σε πέντε μέρη: preset.json («configuration & design»), chapters/*.md («one Markdown file per chapter»), fonts/*.woff2 («the typefaces themselves»), images/ · SVG («every picture, embedded») και resources («tables, figures & captions»). Λεζάντα: «A plain ZIP: open, documented, MIT-licensed. Any tool can read and write it.»",
      narration: "Το Postext είναι ένα ανοιχτό πρότυπο: ένα φορητό αρχείο, τεκμηριωμένο και με άδεια MIT, που μπορεί να το διαβάσει και να το γράψει οποιοδήποτε εργαλείο.",
    },
    {
      time: "1:58",
      scene: "«The showcase · set by the real engine»: ένας τοίχος από σελίδες βιβλίου απομακρύνεται σε προοπτική, ενώ ένας μετρητής φτάνει τις 48 σελίδες. Κείμενο: «12 chapters, 3 parts, a cover, laid out in about half a second. Every page of the Postext guide, computed in a browser by postext v1.7.0 for this film. Nothing placed by hand.» Ακολουθούν ετικέτες: «Textbooks», «Magazines», «Literary editions», «Catalogues».",
      narration: "Γι’ αυτό μπορεί να σελιδοποιήσει βιβλία εκατοντάδων σελίδων σε δέκατα του δευτερολέπτου.",
    },
    {
      time: "2:05",
      scene: "Τελική κάρτα: το λογότυπο του Postext με το σύνθημα «The programmable typesetter for the web», η διεύθυνση postext.dev, μια γραμμή τερματικού που πληκτρολογεί «$ pnpm add postext» και το υποσέλιδο «Open source · MIT · github.com/drnachio/postext».",
      narration: "Postext. Ανοιχτός κώδικας, στο postext.dev.",
    },
  ],
  tutorial: [
    {
      time: "0:00",
      scene: "Κάρτα τίτλου: το λογότυπο του Postext, η επιγραφή «Tutorial · 5 steps» και ο τίτλος «Turn your publication into Postext with an AI agent. No code.»",
    },
    {
      time: "0:03",
      scene: "«Your publication already exists.» Τρεις σελίδες στοιχειοθετημένες με το Postext, ένα βιβλίο, ένα εγχειρίδιο και ένα περιοδικό, πέφτουν μία μία, με τις ετικέτες «InDesign (IDML)», «Word (DOCX)» και «PDF». Μαζεύονται αριστερά, ένα διακεκομμένο χρυσό βέλος περνά από ένα σήμα «AI agent» και εμφανίζεται ένα εικονίδιο αρχείου με όνομα my-book.postext, κάτω από το «An agent turns it into Postext. Five steps. A few well-written requests.»",
      narration: "Έχετε ήδη μια έκδοση: ένα βιβλίο, ένα εγχειρίδιο, ένα περιοδικό. Βρίσκεται στο InDesign, στο Word ή σε ένα PDF. Σε αυτό το σεμινάριο, ένας πράκτορας τεχνητής νοημοσύνης θα τη μετατρέψει σε Postext για εσάς. Χωρίς κώδικα: μόνο πέντε βήματα και μερικά καλογραμμένα αιτήματα.",
    },
    {
      time: "0:23",
      scene: "«The plan»: πέντε αριθμημένες κάρτες εμφανίζονται καθώς ονομάζεται κάθε βήμα: «01 Prepare the folder», «02 Bring the vector originals», «03 Add a reference», «04 Ask the agent», «05 Check in the sandbox».",
      narration: "Το σχέδιο είναι το εξής: ετοιμάστε τον φάκελο, φέρτε τα πρωτότυπα των εικονογραφήσεων, προσθέστε ένα δείγμα αναφοράς, ζητήστε το από τον πράκτορα και ελέγξτε το αποτέλεσμα.",
    },
    {
      time: "0:33",
      scene: "Βήμα 01, ο φάκελος: «One project, one folder.» Ένας μεγάλος φάκελος, ο my-book/, αιωρείται ανάμεσα σε δέκα σκόρπια αρχεία, όπως τα MinionPro-Regular.otf, cover.jpg, fig-2-1.ai, chapter-01.docx, map.svg, book.idml και chart.pdf. Ένα παράθυρο ανοίγει στο δέντρο του φακέλου και κάθε αρχείο πετά στον υποφάκελό του καθώς αυτός ονομάζεται: reference.pdf («how it must look», «step 03»), fonts/ («Minion Pro, Myriad…», «.otf .ttf .woff2»), images/ («photos», «.jpg .png»), artwork/ («vector originals», «.ai .svg .pdf») και text/ («Word, InDesign IDML…»).",
      narration: "Βήμα πρώτο: βάλτε τα πάντα σε έναν μόνο φάκελο στον υπολογιστή σας. Ένα έργο, ένας φάκελος. Μέσα, δώστε σε κάθε είδος υλικού τον δικό του υποφάκελο: τις γραμματοσειρές, τις εικόνες, τις εικονογραφήσεις και τα αρχεία κειμένου.",
    },
    {
      time: "0:50",
      scene: "Η γραμμή του fonts/ επισημαίνεται και μια κάρτα με τίτλο «Fonts» δείχνει ένα μεγάλο «Aa», τα στιλ «Regular», «Italic» και «Bold», τις μορφές «OTF», «TTF» και «WOFF2», και τη σημείωση «Only the fonts you include can be used.» Έπειτα «The tidier the folder, the less it guesses.», ενώ κάθε υποφάκελος στο δέντρο παίρνει σημάδι επιβεβαίωσης.",
      narration: "Μην ξεχάσετε τις γραμματοσειρές. Δίνουν στη σχεδίαση τη φωνή της, και ο πράκτορας μπορεί να χρησιμοποιήσει μόνο όσες συμπεριλάβετε. Όσο πιο τακτοποιημένος είναι ο φάκελος, τόσο λιγότερα θα χρειαστεί να μαντέψει ο πράκτορας.",
    },
    {
      time: "1:03",
      scene: "Βήμα 02, τα διανυσματικά πρωτότυπα: «Bring the originals.» Ένα διάγραμμα, ένα γράφημα και ένας χάρτης σχεδιάζονται ως γραμμικό σχέδιο με ορατά τα σημεία αγκύρωσης, και εμφανίζονται τρία εικονίδια αρχείων: «.ai Illustrator», «.svg SVG» και «.pdf PDF».",
      narration: "Βήμα δεύτερο: αν οι εικονογραφήσεις σας είναι διανυσματικά γραφικά, όπως διαγράμματα, γραφήματα ή χάρτες, βρείτε τα πρωτότυπα αρχεία: Illustrator, SVG ή PDF.",
    },
    {
      time: "1:14",
      scene: "Δύο πάνελ δείχνουν την ίδια εικόνα, ένα διάγραμμα όπου τα «Manuscript» και «Template» δείχνουν και τα δύο προς τα «Pages», με τη λεζάντα «Fig. 2.1 Content and design meet.» Αριστερά, το «Cut from the PDF: a photo of the drawing» θολώνει και γεμίζει τετραγωνάκια καθώς η προβολή μεγεθύνεται· δεξιά, το «The original: the drawing itself» μένει καθαρό. Το αριστερό πάνελ σβήνει, οι ετικέτες του πρωτοτύπου ξαναγράφονται στα ισπανικά («Manuscrito», «Plantilla», «Páginas»), σημάδια κοπής το πλαισιώνουν, και τρία σημάδια επιβεβαίωσης γράφουν «Sharp at any size», «Labels are live text» και «Print master → press».",
      narration: "Μια εικόνα κομμένη από το τελικό PDF δεν είναι πολύ περισσότερο από μια φωτογραφία του σχεδίου. Το πρωτότυπο είναι το ίδιο το σχέδιο. Με αυτό, ο πράκτορας ξαναφτιάχνει κάθε εικόνα: καθαρή σε οποιοδήποτε μέγεθος, με τις ετικέτες της ακόμη ως πραγματικό κείμενο, έτοιμη για μετάφραση. Και για την εκτύπωση, το πρωτότυπο πηγαίνει στο πιεστήριο ανέγγιχτο.",
    },
    {
      time: "1:37",
      scene: "Βήμα 03, η αναφορά: «Show how it should look.» Στο δέντρο του φακέλου, το reference.pdf επισημαίνεται με την ετικέτα «In the root»· μια σελίδα πετά έξω από αυτό και γίνεται μια μεγάλη σελίδα βιβλίου δύο στηλών με την ένδειξη reference.pdf.",
      narration: "Το τρίτο βήμα είναι ουσιώδες: στη ρίζα του φακέλου, συμπεριλάβετε ένα αρχείο που δείχνει καθαρά πώς πρέπει να είναι το τελικό προϊόν. Ένα PDF είναι ιδανικό.",
    },
    {
      time: "1:47",
      scene: "Πάνω στη σελίδα εμφανίζονται μετρήσεις: περιγράμματα στηλών, διάκενο 9 mm, περιθώριο 20 mm, ετικέτες για την επικεφαλίδα («Fraunces 28 pt»), το κυρίως κείμενο («Lora 9.4/13.6 pt») και ένα πλαίσιο («tinted, 1 rule»), και γραμμές βάσης με διάστιχο 13,6 pt. Ένα αρχείο, το spec-sheet.md, συμπληρώνεται: σελίδα 210 × 280 mm· περιθώρια 24 · 20 · 22 · 20 mm, κατοπτρικά· 2 στήλες, διάκενο 9 mm· πλέγμα γραμμών βάσης 13,6 pt· κυρίως κείμενο Lora 9,4 / 13,6 pt, πλήρης στοίχιση· επικεφαλίδες Fraunces 28 pt · Geist· εναρκτήριες σελίδες με χρωματική ζώνη 101 mm· πλαίσια με τόνο χρώματος και αριστερή γραμμή. Έπειτα η λέξη «Guess» διαγράφεται και το «Measure.» φωτίζεται με χρυσό.",
      narration: "Ο πράκτορας διαβάζει τη σχεδίαση από αυτές τις σελίδες. Μετρά περιθώρια, στήλες, γραμματοσειρές και αποστάσεις, και τα καταγράφει ως κανόνες σελιδοποίησης. Χωρίς αναφορά, θα έπρεπε να μαντέψει. Με αναφορά, μετρά.",
    },
    {
      time: "2:03",
      scene: "Βήμα 04, ο πράκτορας: «Ask for it in plain words.» Ένα παράθυρο με τίτλο «Agent · ~/my-book» ανοίγει δίπλα στα σήματα «Claude Code», «Codex» και «or any other agent». Ένα μήνυμα από το «YOU» πληκτρολογείται: «Install the Postext skill: `npx skills add drnachio/postext --skill postext-port`», και ο πράκτορας απαντά «✓ Skill installed: postext-port». Μια κάρτα για τη δεξιότητα postext-port απαριθμεί τα «A proven workflow», «Everything about Postext» και «Tools to check its own work».",
      narration: "Βήμα τέταρτο: ανοίξτε τον πράκτορά σας, το Claude Code, το Codex ή όποιον χρησιμοποιείτε, σε εκείνον τον φάκελο, και ζητήστε του να εγκαταστήσει τη δεξιότητα του Postext. Μια δεξιότητα είναι ένα πακέτο εξειδικευμένης γνώσης. Αυτή διδάσκει στον πράκτορα πώς να φέρει μια έκδοση στο Postext και του δίνει τα εργαλεία για να ελέγχει τη δουλειά του.",
    },
    {
      time: "2:24",
      scene: "Το επόμενο αίτημα πληκτρολογείται: «Use the postext-port skill to convert this book to Postext. The design is in reference.pdf, the fonts are in fonts/ and the original illustrations are in artwork/: use them instead of cutting figures out of the PDF. Start with chapter 1 only, and show me the spec sheet before you build it.» Δίπλα, τα reference.pdf, fonts/ και artwork/ φωτίζονται στο δέντρο του φακέλου καθώς τα αναφέρει το αίτημα, και εμφανίζεται μια κάρτα που γράφει «Ch. 1».",
      narration: "Έπειτα ζητήστε αυτό που θέλετε, με απλά λόγια. Πείτε του πού βρίσκονται η αναφορά, οι γραμματοσειρές και τα πρωτότυπα, και ζητήστε του να ξεκινήσει με ένα μόνο κεφάλαιο.",
    },
    {
      time: "2:37",
      scene: "Ένα πλέγμα από δώδεκα αχνές σελίδες βιβλίου· η πρώτη έχει χρυσό περίγραμμα. Ένα κυκλικό βέλος μετρά γύρους βελτίωσης πάνω της ώσπου να εμφανιστεί σημάδι επιβεβαίωσης, και τότε φωτίζονται οι άλλες έντεκα. Από κάτω: «Sample chapter → Polish → Extend».",
      narration: "Αν το περιεχόμενο είναι μεγάλο, ξεκινήστε με ένα δείγμα κεφαλαίου. Βελτιώστε το ώσπου να γίνει τέλειο, και μόνο τότε επεκτείνετέ το στα υπόλοιπα.",
    },
    {
      time: "2:46",
      scene: "Ο πράκτορας ρωτά «Faithful copy or redesign?», «Which languages?» και «Print, screen, or both?». Ένας κατάλογος ελέγχου περνά από τα «Take inventory», «Measure the design», «Extract the text», «Fonts and images», «Compare page by page» και «Pack the file», και εμφανίζεται το αρχείο my-book.postext. Ένα τρίτο αίτημα πληκτρολογείται: «Chapter 1 is approved. Convert the remaining chapters with the same design, compare each one with reference.pdf, and pack everything into a single .postext file.» Ο πράκτορας απαντά «✓ 12 chapters · 0 warnings · my-book.postext».",
      narration: "Ο πράκτορας θα κάνει μερικές ερωτήσεις: πιστό αντίγραφο ή νέα σχεδίαση, ποιες γλώσσες, εκτύπωση ή οθόνη. Έπειτα μετρά, εξάγει, συναρμολογεί και ελέγχει. Και σας παραδίδει ένα αρχείο Postext. Μόλις το δείγμα είναι σωστό, η επέκταση σε όλο το βιβλίο είναι απλώς ένα ακόμη αίτημα.",
    },
    {
      time: "3:14",
      scene: "Βήμα 05, το Sandbox: «Check it, page by page.» Σε ένα παράθυρο προγράμματος περιήγησης πληκτρολογείται η διεύθυνση postext.dev/sandbox. Ο δείκτης πατά «Books» στην πλευρική στήλη, μετά «New» και μετά «Open a .postext file…»· το αρχείο πετά μέσα, το «My book, 12 chapters · 184 pages» εμφανίζεται στην κορυφή της λίστας και οι πρώτες του σελίδες ανοίγουν στην προβολή καμβά· οι καρτέλες προβολής γράφουν «Canvas», «HTML», «PDF», «Folio» και «EPUB 3».",
      narration: "Βήμα πέμπτο: ανοίξτε το Sandbox του Postext στο postext.dev. Στα Βιβλία, επιλέξτε Νέο και ανοίξτε το αρχείο σας.",
    },
    {
      time: "3:24",
      scene: "Η σελίδα αναφοράς και η σελίδα του Postext στέκονται δίπλα δίπλα, με τις ετικέτες «Reference» και «Postext», και μια χρυσή γραμμή σαρώνει και τις δύο προς τα κάτω. Το πάνελ «Checks» ανοίγει με ένδειξη 3 και απαριθμεί τα «Widow (p. 4)», «Loose line (p. 7)» και «Figure does not fit (p. 9)»· κόκκινα πλαίσια σημειώνουν κάθε πρόβλημα στη σελίδα του Postext.",
      narration: "Περάστε το σελίδα προς σελίδα, δίπλα στην αναφορά σας. Το πάνελ Έλεγχοι σας υποδεικνύει τα προβλήματα: χήρες γραμμές, αραιές γραμμές, εικόνες που δεν χωρούν.",
    },
    {
      time: "3:35",
      scene: "Δύο σειρές από σκελετούς σελίδων, «Reference · PDF» και «Postext · reflowed». Στη σειρά με το ρευστό κείμενο, μια εικόνα ταξιδεύει από την πρώτη σελίδα στην κορυφή της δεύτερης, και μια διακεκομμένη γραμμή ενώνει τις δύο θέσεις της. Κείμενο: «Same rules, not the same pages. The content flows: a figure or a page break may land elsewhere.» Έπειτα ένα σύμβολο ισότητας ενώνει κάθε ζεύγος σελίδων κάτω από το «What must match»: «Margins and baseline grid», «Typography», «Figure and box styles», «Clean pages: no widows, even columns». Ένα κόκκινο πάνελ με το σύμβολο ≠ γράφει «Hand-made craft decisions: not rules, so they can’t set changing content».",
      narration: "Κάτι που πρέπει να έχετε υπόψη: οι σελίδες δεν χρειάζεται να είναι ίδιες με το PDF σας. Το Postext έχει μάθει τους κανόνες σελιδοποίησης, και το περιεχόμενό σας τώρα ρέει, οπότε μια εικόνα ή μια αλλαγή σελίδας μπορεί να καταλήξει αλλού. Αυτό που πρέπει να ταιριάζει είναι η ποιότητα: οι ίδιες προδιαγραφές παραγωγής. Όταν σελιδοποιούμε με το χέρι, παίρνουμε μικρές αποφάσεις τέχνης που δεν είναι κανόνες. Και μόνο κανόνες μπορούν να στοιχειοθετήσουν περιεχόμενο που αλλάζει συνεχώς.",
    },
    {
      time: "4:03",
      scene: "Το παράθυρο του πράκτορα επιστρέφει με ένα τέταρτο αίτημα: «In the sandbox, chapter 2, page 7: the “Remember” box is split across two columns, and the running head is missing. Checks shows 3 loose lines. Fix it and pack the file again.» Επισυνάπτεται ένα στιγμιότυπο οθόνης, το screenshot-ch2-p7.png. Έπειτα ένας βρόχος ανάμεσα σε «Sandbox (check)» και «Agent (fix)» περνά από τους γύρους 1 έως 3, ενώ ο αριθμός των προειδοποιήσεων πέφτει από 3 σε 0, και τελειώνει με ένα σημάδι επιβεβαίωσης και το «Exactly right.»",
      narration: "Έπειτα πείτε στον πράκτορα τι βλέπετε, όσο πιο συγκεκριμένα μπορείτε: το κεφάλαιο, τη σελίδα και τι δεν πάει καλά. Ένα στιγμιότυπο οθόνης βοηθά. Ανοίξτε τη νέα εκδοχή, ελέγξτε ξανά και επαναλάβετε. Κάθε γύρος φέρνει το αποτέλεσμα πιο κοντά, ώσπου να γίνει ακριβώς σωστό.",
    },
    {
      time: "4:23",
      scene: "«Not just a Postext version.» Το αρχείο my-book.postext χωρίζεται στα δύο κατά μήκος μιας χρυσής γραμμής. Αριστερά, «Content (what it says)»: το chapters/en/02-the-cell.md, με την επικεφαλίδα «The cell», μια πρόταση που παραπέμπει στην εικόνα fig-cell και ένα πλαίσιο «remember». Δεξιά, «Form (how it looks)»: ένα πρότυπο που συνάγεται από το πρωτότυπό σας, με σελίδα 210 × 280 mm κατοπτρική, 2 στήλες με διάκενο 9 mm, κυρίως κείμενο Lora 9,4/13,6 σε πλήρη στοίχιση, αριθμημένες επικεφαλίδες Fraunces, πλαίσια «remember» με τόνο χρώματος και γραμμή, και εικόνες που μετακινούνται στην κορυφή της στήλης.",
      narration: "Και αυτό είναι το καλύτερο: δεν φτιάξατε απλώς μια εκδοχή Postext του περιεχομένου σας. Χωρίσατε το περιεχόμενο από τη μορφή. Το κείμενο ζει σε καθαρά κεφάλαια. Η σχεδίαση ζει σε ένα πρότυπο, με κανόνες σελιδοποίησης που συνάγονται από το πρωτότυπό σας.",
    },
    {
      time: "4:39",
      scene: "Ετικέτες φωτίζονται για τα «Correct», «Extend» και «Translate» πάνω από μια σειρά σελίδων βιβλίου: μια γραμμή επισημαίνεται και μια λάμψη διασχίζει τις σελίδες, δύο ακόμη σελίδες γλιστρούν μέσα, και οι σελίδες γυρίζουν στην ισπανική έκδοση. Ένα αίτημα πληκτρολογείται: «Add a Spanish edition: translate the chapters, captions and diagram labels, and keep the same design.» Λεζάντα: «Same rules. New content. Pages set themselves.» Έπειτα «One file, the whole book.»: ένα εικονίδιο .postext διακλαδώνεται σε μια σελίδα με σημάδια κοπής («Print-ready PDF»), έναν αναγνώστη ηλεκτρονικών βιβλίων με το κείμενο ρευστό στην οθόνη του («EPUB e-book»), ένα παράθυρο προγράμματος περιήγησης («Web reader») και ένα ζεύγος σελίδων («Every page, set»).",
      narration: "Έτσι, όταν το περιεχόμενό σας αλλάζει, όταν το διορθώνετε, το επεκτείνετε ή το μεταφράζετε, δεν χρειάζεται να σκεφτείτε τη σελιδοποίηση. Το Postext το στοιχειοθετεί ξανά, ακολουθώντας τους ίδιους κανόνες. Ένα αρχείο για όλο το βιβλίο: ένα PDF έτοιμο για εκτύπωση, ένα ηλεκτρονικό βιβλίο EPUB, ένας αναγνώστης για τον ιστό και σελίδες που στοιχειοθετούνται μόνες τους.",
    },
    {
      time: "5:03",
      scene: "Τελική κάρτα: το λογότυπο του Postext, το σύνθημα «The programmable typesetter for the web», το postext.dev, μια ετικέτα που γράφει «The prompts from this video are in the description ↓» και το υποσέλιδο «Open source · MIT · github.com/drnachio/postext».",
      narration: "Postext. Ανοιχτός κώδικας, στο postext.dev. Θα βρείτε τα παραδείγματα αιτημάτων στην περιγραφή.",
    },
  ],
};
