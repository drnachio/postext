// The Sandbox hosted at postext.dev, in a frame. `embed=1` hides its cookie
// banner: consent belongs to the page that shows the frame. The path picks
// the interface language; the fragment can open a book, here the guide.
const frame = document.getElementById('sandbox');
const lang = document.getElementById('lang');

// The Sandbox's interface languages. Only these go into the address, so a
// value read from the page never reaches the frame as is.
const LOCALES = ['en', 'es', 'ca', 'de', 'el', 'fr', 'it', 'pt', 'ru', 'zh', 'ja', 'ar'];

function show(value) {
  const locale = LOCALES.includes(value) ? value : 'en';
  frame.src = `https://postext.dev/${locale}/sandbox?embed=1#preset=postext-guide`;
}

lang.addEventListener('change', () => show(lang.value));
show(lang.value);
