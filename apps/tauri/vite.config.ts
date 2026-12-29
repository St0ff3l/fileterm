import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Monaco 0.58 embeds DOMPurify 3.4.17 via a relative import. Redirect both dev prebundling and production.
const alias = { './dompurify/dompurify.js': fileURLToPath(import.meta.resolve('dompurify')) }

export default defineConfig({
  base: './',
  plugins: [react()],
  resolve: { alias },
  optimizeDeps: { rolldownOptions: { resolve: { alias } } },
  build: {
    // Monaco's TypeScript worker is a lazy-loaded, self-contained language service.
    // Its expected size is not representative of the initial renderer bundle.
    chunkSizeWarningLimit: 7_000
  },
  css: {
    // Use Vite's native Rust CSS transformer to avoid the minute-long
    // PostCSS/Rolldown source transform on the nested stylesheet entry.
    transformer: 'lightningcss'
  },
  server: {
    port: 5188,
    strictPort: true,
    proxy: {
      '/api': {
        target: process.env.FILETERM_WEB_ORIGIN || 'http://127.0.0.1:18420',
        // Preserve the browser's Host so the Web runtime's Origin check sees
        // the same authority on proxied RPC and WebSocket requests.
        changeOrigin: false,
        ws: true
      },
      '/healthz': {
        target: process.env.FILETERM_WEB_ORIGIN || 'http://127.0.0.1:18420',
        changeOrigin: true
      }
    }
  }
})
