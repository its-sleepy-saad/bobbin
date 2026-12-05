import { defineConfig } from "vite";
import { resolve } from "node:path";

export default defineConfig({
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    outDir: "dist",
    target: "es2021",
    rollupOptions: { input: { main: resolve(__dirname, "index.html"), card: resolve(__dirname, "card.html"), breath: resolve(__dirname, "breath.html") } }
  }
});
