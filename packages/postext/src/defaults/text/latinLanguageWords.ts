// The words exercises, covers and the Word placeholders print in the
// Latin-script languages of #1965, keyed by the primary language subtag
// as those tables are (`sr-latn` where the caller reads Serbian's script).

/** Exercise, true/false letters, solutions, check, show and hide the
 *  solution, try again, right, wrong, hint, blank, score, across, down,
 *  check (n left), no checks left, try again (n left). */
type ExerciseRow = [string, [string, string], string, string, string, string, string, string, string, string, string, string, string, string, string, string, string];

const EXERCISE_ROWS: Readonly<Record<string, ExerciseRow>> = {
  pl: ['Ćwiczenie', ['P', 'F'], 'Rozwiązania', 'Sprawdź', 'Pokaż rozwiązanie', 'Ukryj rozwiązanie', 'Zacznij od nowa', 'Dobrze!', 'Nie całkiem', 'Podpowiedź', 'luka', '{right} z {total}', 'Poziomo', 'Pionowo', 'Sprawdź (zostało {n})', 'Brak sprawdzeń', 'Zacznij od nowa (zostało {n})'],
  cs: ['Cvičení', ['A', 'N'], 'Řešení', 'Zkontrolovat', 'Ukázat řešení', 'Skrýt řešení', 'Začít znovu', 'Správně!', 'Ne tak docela', 'Nápověda', 'mezera', '{right} z {total}', 'Vodorovně', 'Svisle', 'Zkontrolovat (zbývá {n})', 'Žádné další kontroly', 'Začít znovu (zbývá {n})'],
  sk: ['Cvičenie', ['P', 'N'], 'Riešenia', 'Skontrolovať', 'Ukázať riešenie', 'Skryť riešenie', 'Začať znova', 'Správne!', 'Nie celkom', 'Nápoveda', 'medzera', '{right} z {total}', 'Vodorovne', 'Zvisle', 'Skontrolovať (zostáva {n})', 'Žiadne ďalšie kontroly', 'Začať znova (zostáva {n})'],
  hu: ['Feladat', ['I', 'H'], 'Megoldások', 'Ellenőrzés', 'Megoldás mutatása', 'Megoldás elrejtése', 'Újrakezdés', 'Helyes!', 'Nem egészen', 'Tipp', 'hézag', '{right}/{total} helyes', 'Vízszintes', 'Függőleges', 'Ellenőrzés (még {n})', 'Nincs több ellenőrzés', 'Újrakezdés (még {n})'],
  sv: ['Övning', ['S', 'F'], 'Lösningar', 'Kontrollera', 'Visa lösningen', 'Dölj lösningen', 'Börja om', 'Rätt!', 'Inte riktigt', 'Ledtråd', 'lucka', '{right} av {total} rätt', 'Vågrätt', 'Lodrätt', 'Kontrollera ({n} kvar)', 'Inga kontroller kvar', 'Börja om ({n} kvar)'],
  da: ['Øvelse', ['S', 'F'], 'Løsninger', 'Tjek', 'Vis løsningen', 'Skjul løsningen', 'Start forfra', 'Rigtigt!', 'Ikke helt', 'Tip', 'hul', '{right} af {total} rigtige', 'Vandret', 'Lodret', 'Tjek ({n} tilbage)', 'Ingen tjek tilbage', 'Start forfra ({n} tilbage)'],
  nb: ['Oppgave', ['R', 'G'], 'Løsninger', 'Sjekk', 'Vis løsningen', 'Skjul løsningen', 'Start på nytt', 'Riktig!', 'Ikke helt', 'Hint', 'tomrom', '{right} av {total} riktige', 'Vannrett', 'Loddrett', 'Sjekk ({n} igjen)', 'Ingen sjekker igjen', 'Start på nytt ({n} igjen)'],
  nn: ['Oppgåve', ['R', 'G'], 'Løysingar', 'Sjekk', 'Vis løysinga', 'Gøym løysinga', 'Start på nytt', 'Rett!', 'Ikkje heilt', 'Hint', 'tomrom', '{right} av {total} rette', 'Vassrett', 'Loddrett', 'Sjekk ({n} att)', 'Ingen sjekkar att', 'Start på nytt ({n} att)'],
  fi: ['Tehtävä', ['O', 'V'], 'Ratkaisut', 'Tarkista', 'Näytä ratkaisu', 'Piilota ratkaisu', 'Aloita alusta', 'Oikein!', 'Ei aivan', 'Vihje', 'aukko', '{right}/{total} oikein', 'Vaakaan', 'Pystyyn', 'Tarkista ({n} jäljellä)', 'Ei tarkistuksia jäljellä', 'Aloita alusta ({n} jäljellä)'],
  is: ['Æfing', ['R', 'Ó'], 'Lausnir', 'Athuga', 'Sýna lausn', 'Fela lausn', 'Byrja aftur', 'Rétt!', 'Ekki alveg', 'Vísbending', 'eyða', '{right} af {total} rétt', 'Lárétt', 'Lóðrétt', 'Athuga ({n} eftir)', 'Engar athuganir eftir', 'Byrja aftur ({n} eftir)'],
  et: ['Harjutus', ['Õ', 'V'], 'Lahendused', 'Kontrolli', 'Näita lahendust', 'Peida lahendus', 'Alusta uuesti', 'Õige!', 'Päris nii mitte', 'Vihje', 'lünk', '{right}/{total} õige', 'Paremale', 'Alla', 'Kontrolli ({n} alles)', 'Kontrolle pole enam', 'Alusta uuesti ({n} alles)'],
  lt: ['Pratimas', ['T', 'N'], 'Sprendimai', 'Tikrinti', 'Rodyti sprendimą', 'Slėpti sprendimą', 'Pradėti iš naujo', 'Teisingai!', 'Ne visai', 'Užuomina', 'tarpas', '{right} iš {total}', 'Horizontaliai', 'Vertikaliai', 'Tikrinti (liko {n})', 'Tikrinimų nebeliko', 'Pradėti iš naujo (liko {n})'],
  lv: ['Uzdevums', ['P', 'N'], 'Atrisinājumi', 'Pārbaudīt', 'Rādīt atrisinājumu', 'Slēpt atrisinājumu', 'Sākt no jauna', 'Pareizi!', 'Ne gluži', 'Padoms', 'tukšums', '{right} no {total}', 'Horizontāli', 'Vertikāli', 'Pārbaudīt (atlikušas {n})', 'Pārbaužu vairs nav', 'Sākt no jauna (atlikušas {n})'],
  hr: ['Zadatak', ['T', 'N'], 'Rješenja', 'Provjeri', 'Prikaži rješenje', 'Sakrij rješenje', 'Počni ispočetka', 'Točno!', 'Ne baš', 'Savjet', 'praznina', '{right} od {total}', 'Vodoravno', 'Okomito', 'Provjeri (preostalo {n})', 'Nema više provjera', 'Počni ispočetka (preostalo {n})'],
  sl: ['Vaja', ['P', 'N'], 'Rešitve', 'Preveri', 'Pokaži rešitev', 'Skrij rešitev', 'Začni znova', 'Pravilno!', 'Ne čisto', 'Namig', 'vrzel', '{right} od {total}', 'Vodoravno', 'Navpično', 'Preveri (še {n})', 'Ni več preverjanj', 'Začni znova (še {n})'],
  'sr-latn': ['Vežba', ['T', 'N'], 'Rešenja', 'Proveri', 'Prikaži rešenje', 'Sakrij rešenje', 'Počni ponovo', 'Tačno!', 'Ne baš', 'Savet', 'praznina', '{right} od {total}', 'Vodoravno', 'Uspravno', 'Proveri (preostalo {n})', 'Nema više provera', 'Počni ponovo (preostalo {n})'],
  ro: ['Exercițiu', ['A', 'F'], 'Soluții', 'Verifică', 'Arată soluția', 'Ascunde soluția', 'Ia-o de la capăt', 'Corect!', 'Nu chiar', 'Indiciu', 'spațiu liber', '{right} din {total}', 'Orizontal', 'Vertical', 'Verifică (mai sunt {n})', 'Nu mai sunt verificări', 'Ia-o de la capăt (mai sunt {n})'],
  tr: ['Alıştırma', ['D', 'Y'], 'Çözümler', 'Denetle', 'Çözümü göster', 'Çözümü gizle', 'Baştan başla', 'Doğru!', 'Tam değil', 'İpucu', 'boşluk', '{total} sorudan {right} doğru', 'Soldan sağa', 'Yukarıdan aşağıya', 'Denetle ({n} kaldı)', 'Denetim hakkı kalmadı', 'Baştan başla ({n} kaldı)'],
  cy: ['Ymarfer', ['C', 'A'], 'Atebion', 'Gwirio', 'Dangos yr ateb', 'Cuddio’r ateb', 'Dechrau eto', 'Cywir!', 'Ddim yn hollol', 'Awgrym', 'bwlch', '{right} o {total} yn gywir', 'Ar draws', 'I lawr', 'Gwirio ({n} ar ôl)', 'Dim gwiriadau ar ôl', 'Dechrau eto ({n} ar ôl)'],
  ga: ['Cleachtadh', ['F', 'B'], 'Freagraí', 'Seiceáil', 'Taispeáin an freagra', 'Folaigh an freagra', 'Tosaigh arís', 'Ceart!', 'Ní go díreach', 'Leid', 'bearna', '{right} as {total} ceart', 'Trasna', 'Síos', 'Seiceáil ({n} fágtha)', 'Níl seiceáil ar bith fágtha', 'Tosaigh arís ({n} fágtha)'],
  eu: ['Ariketa', ['E', 'F'], 'Ebazpenak', 'Egiaztatu', 'Erakutsi ebazpena', 'Ezkutatu ebazpena', 'Hasi berriro', 'Zuzena!', 'Ez guztiz', 'Pista', 'hutsunea', '{right}/{total} zuzen', 'Horizontalean', 'Bertikalean', 'Egiaztatu ({n} geratzen dira)', 'Ez da egiaztapenik geratzen', 'Hasi berriro ({n} geratzen dira)'],
  gl: ['Exercicio', ['V', 'F'], 'Solucións', 'Comprobar', 'Ver a solución', 'Agochar a solución', 'Comezar de novo', 'Correcto!', 'Non de todo', 'Pista', 'oco', '{right} de {total} ben', 'Horizontais', 'Verticais', 'Comprobar (quedan {n})', 'Sen máis comprobacións', 'Comezar de novo (quedan {n})'],
  af: ['Oefening', ['W', 'O'], 'Oplossings', 'Kontroleer', 'Wys die oplossing', 'Versteek die oplossing', 'Begin weer', 'Reg!', 'Nie heeltemal nie', 'Wenk', 'oop spasie', '{right} uit {total} reg', 'Dwars', 'Af', 'Kontroleer ({n} oor)', 'Geen kontroles oor nie', 'Begin weer ({n} oor)'],
  la: ['Exercitatio', ['V', 'F'], 'Solutiones', 'Proba', 'Solutionem ostende', 'Solutionem cela', 'Iterum incipe', 'Recte!', 'Non omnino', 'Indicium', 'lacuna', '{right} ex {total} recte', 'Transversa', 'Deorsum', 'Proba (restant {n})', 'Nullae probationes restant', 'Iterum incipe (restant {n})'],
};

/** The exercise words, as `defaults/boxes/exercises.ts` reads them. */
export const LATIN_EXERCISE_WORDS = Object.fromEntries(Object.entries(EXERCISE_ROWS).map(([k, r]) => [k, {
  exercise: r[0], trueFalse: r[1], solutions: r[2], check: r[3], showSolution: r[4], hideSolution: r[5], reset: r[6], correct: r[7], wrong: r[8],
  hint: r[9], blank: r[10], score: r[11], across: r[12], down: r[13], checkLeft: r[14], noChecksLeft: r[15], resetLeft: r[16],
}]));

/** "ISBN of the complete work" on a volume's cover. */
export const LATIN_WORK_ISBN: Readonly<Record<string, string>> = {
  pl: 'ISBN całości', cs: 'ISBN celého díla', sk: 'ISBN celého diela', hu: 'A teljes mű ISBN-je', sv: 'ISBN för hela verket',
  da: 'ISBN for hele værket', nb: 'ISBN for hele verket', nn: 'ISBN for heile verket', fi: 'Koko teoksen ISBN', is: 'ISBN heildarverksins',
  et: 'Kogu teose ISBN', lt: 'Viso leidinio ISBN', lv: 'Visa izdevuma ISBN', hr: 'ISBN cjelokupnog djela', sl: 'ISBN celotnega dela',
  'sr-latn': 'ISBN celog dela', ro: 'ISBN opera completă', tr: 'Takım ISBN', cy: 'ISBN y gwaith cyflawn', ga: 'ISBN an tsaothair iomláin',
  eu: 'Lan osoaren ISBNa', gl: 'ISBN obra completa', af: 'ISBN van die volledige werk', la: 'ISBN operis integri',
};

/** The Word placeholders of a composed page, a comic page and a strip,
 *  and where to see them. */
export const LATIN_PAGE_WORDS: Readonly<Record<string, { composedPage: string; comicPage: string; strip: string; see: string }>> = Object.fromEntries(Object.entries({
  pl: ['Strona składana', 'Strona komiksu', 'Pasek komiksowy', 'zob. PDF'], cs: ['Sázená strana', 'Komiksová strana', 'Komiksový strip', 'viz PDF'],
  sk: ['Sádzaná strana', 'Komiksová strana', 'Komiksový strip', 'pozri PDF'], hu: ['Tördelt oldal', 'Képregényoldal', 'Képsor', 'lásd a PDF-et'],
  sv: ['Komponerad sida', 'Seriesida', 'Tecknad serie', 'se PDF:en'], da: ['Komponeret side', 'Tegneserieside', 'Stribe', 'se PDF’en'],
  nb: ['Komponert side', 'Tegneserieside', 'Stripe', 'se PDF-en'], nn: ['Komponert side', 'Teikneserieside', 'Stripe', 'sjå PDF-en'],
  fi: ['Taitettu sivu', 'Sarjakuvasivu', 'Sarjakuvastrippi', 'katso PDF'], is: ['Umbrotin síða', 'Myndasögusíða', 'Myndasögurenningur', 'sjá PDF-skjalið'],
  et: ['Küljendatud lehekülg', 'Koomiksilehekülg', 'Koomiksiriba', 'vt PDF-i'], lt: ['Maketuotas puslapis', 'Komikso puslapis', 'Komikso juosta', 'žr. PDF'],
  lv: ['Maketēta lappuse', 'Komiksa lappuse', 'Komiksa josla', 'sk. PDF'], hr: ['Prelomljena stranica', 'Stranica stripa', 'Strip u traci', 'vidi PDF'],
  sl: ['Oblikovana stran', 'Stran stripa', 'Stripovski pas', 'glej PDF'], 'sr-latn': ['Prelomljena strana', 'Strana stripa', 'Strip u traci', 'vidi PDF'],
  ro: ['Pagină compusă', 'Pagină de bandă desenată', 'Bandă desenată', 'vezi PDF-ul'], tr: ['Dizilmiş sayfa', 'Çizgi roman sayfası', 'Karikatür şeridi', 'PDF’e bakın'],
  cy: ['Tudalen gyfansawdd', 'Tudalen comig', 'Stribed comig', 'gweler y PDF'], ga: ['Leathanach comhdhéanta', 'Leathanach greannáin', 'Stiall ghreannáin', 'féach an PDF'],
  eu: ['Orrialde konposatua', 'Komiki-orrialdea', 'Komiki-tira', 'ikus PDFa'], gl: ['Páxina composta', 'Páxina de banda deseñada', 'Tira de banda deseñada', 'véxase o PDF'],
  af: ['Saamgestelde bladsy', 'Strokiesbladsy', 'Strokiesprent', 'sien die PDF'], la: ['Pagina composita', 'Pagina fabulae pictae', 'Fascia fabulae pictae', 'vide PDF'],
}).map(([k, [composedPage, comicPage, strip, see]]) => [k, { composedPage, comicPage, strip, see }]));

/** The note in place of a word search or crossword grid in Word. */
export const LATIN_GRID_NOTE: Readonly<Record<string, string>> = {
  pl: 'Siatka jest w pliku PDF.', cs: 'Mřížka je v PDF.', sk: 'Mriežka je v PDF.', hu: 'A rács a PDF-ben található.', sv: 'Rutnätet finns i PDF:en.',
  da: 'Gitteret findes i PDF’en.', nb: 'Rutenettet står i PDF-en.', nn: 'Rutenettet står i PDF-en.', fi: 'Ruudukko on PDF:ssä.', is: 'Reitirnir eru í PDF-skjalinu.',
  et: 'Ruudustik on PDF-is.', lt: 'Tinklelis yra PDF faile.', lv: 'Režģis ir PDF failā.', hr: 'Mreža je u PDF-u.', sl: 'Mreža je v PDF-ju.',
  'sr-latn': 'Mreža je u PDF-u.', ro: 'Grila este în PDF.', tr: 'Bulmaca PDF’te.', cy: 'Mae’r grid yn y PDF.', ga: 'Tá an ghreille sa PDF.',
  eu: 'Sareta PDFan dago.', gl: 'A grade está no PDF.', af: 'Die rooster is in die PDF.', la: 'Craticula in PDF est.',
};
