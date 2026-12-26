import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [vue()],
  build: { outDir: 'dist', emptyOutDir: true, chunkSizeWarningLimit: 2000 },
  server: { host: true, port: 5211, proxy: { '/api': 'http://127.0.0.1:5210', '/manifest.webmanifest': 'http://127.0.0.1:5210' } },
})
