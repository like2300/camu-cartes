import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5183, strictPort: true, proxy: { '/api': 'http://127.0.0.1:4180' } },
  build: { target: 'es2021' },
})
