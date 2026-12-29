import '@fontsource-variable/instrument-sans/wght.css';
import '@fontsource/shippori-mincho/latin-500.css';
import '@fontsource/shippori-mincho/latin-700.css';
import './styles.css';
import './panel/panel.css';
import './convert/convert.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { standIn } from './core/stand-in';

const root = document.getElementById('root');
if (root) {
  // Before the first picture, so that the season never changes in front of the person.
  const start = await standIn.start();
  createRoot(root).render(
    <StrictMode>
      <App core={standIn} start={start} />
    </StrictMode>,
  );
}
