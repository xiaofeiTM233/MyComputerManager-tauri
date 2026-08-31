import { defineConfig } from "vite";
import { realpathSync } from "node:fs";
import { resolve } from "node:path";

const root = realpathSync(resolve(process.cwd(), "src"));

export default defineConfig({
  clearScreen: false,
  base: "./",
  root,
  server: {
    port: 1420,
    strictPort: true,
    host: false,
    hmr: {
      protocol: "ws",
      host: "localhost",
      port: 1421,
    },
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_"],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2021",
    minify: "esbuild",
    sourcemap: false,
  },
});
