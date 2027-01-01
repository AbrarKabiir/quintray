import '@fontsource-variable/instrument-sans/wght.css';
import '@fontsource/shippori-mincho/latin-500.css';
import '@fontsource/shippori-mincho/latin-700.css';
import './styles.css';
import './panel/panel.css';
import './convert/convert.css';
import './papers/papers.css';
import './papers/pages.css';
import './papers/report.css';
import './papers/reading.css';
import './share/share.css';
import './find/find.css';
import './study/study.css';
import './shell/dialog.css';
import './palette/palette.css';
import './settings/limits.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { core } from '#core';
import { App } from './App';

const FONTS = [
  '500 1em "Shippori Mincho"',
  '700 1em "Shippori Mincho"',
  '1em "Instrument Sans Variable"',
];

const root = document.getElementById('root');
if (root) {
  // Before the first picture, so that no season changes and no word jumps in front of the person.
  // The fonts are part of the app. If one is missing, the app still opens.
  const [start] = await Promise.all([
    core.start(),
    ...FONTS.map((font) => document.fonts.load(font).catch(() => [])),
  ]);
  createRoot(root).render(
    <StrictMode>
      <App core={core} start={start} />
    </StrictMode>,
  );
}
