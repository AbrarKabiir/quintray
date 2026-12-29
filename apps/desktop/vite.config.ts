import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [react()],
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
