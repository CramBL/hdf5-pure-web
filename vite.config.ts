import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import reactFallbackThrottlePlugin from 'vite-plugin-react-fallback-throttle';

export default defineConfig({
  // Set VITE_BASE_PATH="/hdf5-pure-web/" in GitHub Actions for Project Pages,
  // or "/" when deploying to a custom domain.
  base: process.env.VITE_BASE_PATH ?? './',
  plugins: [
    react(),
    // Removes React 19's 300ms Suspense fallback delay (recommended by H5Web 19)
    reactFallbackThrottlePlugin(),
  ],
  build: {
    // H5Web and its WebGL stack are one large, unavoidable chunk.
    chunkSizeWarningLimit: 2000,
  },
  worker: {
    // Required so the Worker can dynamically import() the selected WASM engine bundle
    format: 'es',
  },
});
