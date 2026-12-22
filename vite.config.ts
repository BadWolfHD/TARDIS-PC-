import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Porta fissa: Tauri si aspetta http://localhost:1420 in sviluppo.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2020", sourcemap: false },
  test: { environment: "node" },
});
