// The Sandbox hosted at postext.dev, in a frame. `embed=1` hides its cookie
// banner: consent belongs to the page that shows the frame. The path picks
// the interface language; the fragment can open a book, here the guide.
const frame = document.getElementById('sandbox');
const lang = document.getElementById('lang');

function show(locale) {
  frame.src = `https://postext.dev/${locale}/sandbox?embed=1#preset=postext-guide`;
}

lang.addEventListener('change', () => show(lang.value));
show(lang.value);
