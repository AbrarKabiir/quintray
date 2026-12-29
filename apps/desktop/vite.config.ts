import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import about from './package.json' with { type: 'json' };

// Behind the page is the program. In a browser there is none, so a stand-in takes its place, and it
// never gets into the real app. Tauri sets this variable for the commands that it starts.
const inBrowser = (command: string) => command === 'serve' && !process.env.TAURI_ENV_PLATFORM;
const file = (path: string) => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig(({ command }) => ({
  plugins: [react()],
  resolve: {
    alias: { '#core': file(inBrowser(command) ? 'src/core/stand-in.ts' : 'src/core/real.ts') },
  },
  define: { __VERSION__: JSON.stringify(about.version) },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    watch: { ignored: ['**/src-tauri/**', '**/test-results/**'] },
    // The skies live in design/, two folders up.
    fs: { allow: ['../..'] },
  },
  // WebView2 is always a current Chromium, so nothing is translated for old browsers.
  build: { target: 'chrome120', chunkSizeWarningLimit: 1200, assetsInlineLimit: 0 },
}));
