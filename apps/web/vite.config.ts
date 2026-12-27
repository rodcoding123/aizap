import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    proxy: {
      "/azp": {
        target: "http://127.0.0.1:4242",
        ws: true,
        changeOrigin: true
      },
      "/health": "http://127.0.0.1:4242",
      "/.well-known": "http://127.0.0.1:4242"
    }
  }
});
