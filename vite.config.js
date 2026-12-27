import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'
import { engineBridge } from './scripts/engine-bridge.mjs'

export default defineConfig({
  root: 'src',
  plugins: [vue(), engineBridge()],
  build: { outDir: '../dist', emptyOutDir: true, target: 'esnext', chunkSizeWarningLimit: 4000 },
  server: { host: '127.0.0.1', port: Number(process.env.PORT) || 1420, strictPort: true },
})
