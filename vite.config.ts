import { resolve } from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed dev port and must not clear its own terminal output.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/target/**"] } },
  build: {
    target: "es2022",
    outDir: "dist",
    // index.html: CMF Control UI. dial.html: dial wheel + its settings (src/dial).
    rollupOptions: { input: { main: resolve(__dirname, "index.html"), dial: resolve(__dirname, "dial.html") } },
  },
});
