import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri serves the dev UI from a fixed port and loads the built files in release.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2021", outDir: "dist", emptyOutDir: true },
});
