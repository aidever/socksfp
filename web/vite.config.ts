import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  server: {
    proxy: Object.fromEntries(
      ['/api', '/metrics', '/mode.json', '/openapi.json'].map((k) => [k, 'http://127.0.0.1:9080']),
    ),
  },
  build: {
    cssCodeSplit: false,
    rollupOptions: {
      output: { inlineDynamicImports: true, entryFileNames: 'console.js', assetFileNames: 'console.[ext]' },
    },
  },
})
