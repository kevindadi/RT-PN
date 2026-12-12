import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  optimizeDeps: {
    entries: ["index.html"],
  },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    warmup: {
      clientFiles: ["./index.html", "./src/main.tsx", "./src/App.tsx", "./src/Workbench.tsx"],
    },
    watch: {
      ignored: [
        "**/src-tauri/**",
        "**/engines/**",
        "**/build/**",
        "**/dist/**",
        "**/examples/**",
        "**/docs/**",
        "**/scripts/**",
        "**/.webview2/**",
        "**/.git/**",
      ],
    },
  },
  build: {
    target: "chrome105",
    minify: "esbuild",
    sourcemap: false,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules/react/") || id.includes("node_modules/react-dom/")) {
            return "react";
          }
          if (id.includes("node_modules/@xyflow/")) {
            return "xyflow";
          }
          if (id.includes("node_modules/codemirror/") || id.includes("node_modules/@codemirror/")) {
            return "codemirror";
          }
          if (id.includes("node_modules/lucide-react/")) {
            return "lucide";
          }
        },
      },
    },
  },
});
