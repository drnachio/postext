// The Sandbox as a React component, from npm through esm.sh. The pen loads
// postext-sandbox/styles.css from jsDelivr (Settings › CSS); in an app,
// `import 'postext-sandbox/styles.css'` does the same.
import { createElement as h } from 'https://esm.sh/react@19';
import { createRoot } from 'https://esm.sh/react-dom@19/client';
import { PostextSandbox } from 'https://esm.sh/postext-sandbox?deps=react@19,react-dom@19';

// `locale` picks the interface language and the edition of the built-in
// guide; its translations load on demand.
createRoot(document.getElementById('app')).render(h(PostextSandbox, { locale: 'pt' }));
