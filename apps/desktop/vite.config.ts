import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { version } from './package.json';

export default defineConfig({
  plugins: [react()],
  define: { __VERSION__: JSON.stringify(version) },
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
});
