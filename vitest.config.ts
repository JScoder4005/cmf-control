import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: { environment: "jsdom", setupFiles: ["./src/test-setup.ts"], include: ["src/**/*.test.{ts,tsx}"],
    // dial-control's tests use node:test; they run via `pnpm test:dial`.
    exclude: ["src/dial/**", "**/node_modules/**"] },
});
