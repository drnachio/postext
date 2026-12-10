// A host page around the Sandbox: its own language picker and theme switch,
// a starting book, and the words of the book counted as the reader types.
import { createElement as h, useState } from 'https://esm.sh/react@19';
import { createRoot } from 'https://esm.sh/react-dom@19/client';
import { PostextSandbox, SANDBOX_LABEL_LOCALES } from 'https://esm.sh/postext-sandbox?deps=react@19,react-dom@19';

const markdown = `# The Lantern

The lantern hung from a nail by the door, and every evening someone lit it. Nobody remembered who had put the nail there, or why the lantern was never moved.

## Two columns

Edit this text, or open the guide from the library.`;

const config = {
  page: { sizePreset: '17x24' },
  layout: { layoutType: 'double' },
};

const words = (text) => (text.match(/\p{L}+/gu) ?? []).length;

function App() {
  const [locale, setLocale] = useState('en');
  const [dark, setDark] = useState(false);
  const [count, setCount] = useState(words(markdown));

  const toggleDark = () => {
    document.documentElement.classList.toggle('dark', !dark);
    setDark(!dark);
  };

  return h('div', { id: 'app' },
    h('div', { className: 'bar' },
      h('select', { value: locale, onChange: (e) => setLocale(e.target.value), 'aria-label': 'Language' },
        SANDBOX_LABEL_LOCALES.map((tag) => h('option', { key: tag, value: tag }, tag))),
      h('button', { type: 'button', onClick: toggleDark }, dark ? 'Light' : 'Dark'),
      h('output', null, `${count} words`)),
    h(PostextSandbox, {
      className: 'sandbox',
      locale,
      initialMarkdown: markdown,
      initialConfig: config,
      onMarkdownChange: (md) => setCount(words(md)),
    }));
}

createRoot(document.getElementById('root')).render(h(App));
