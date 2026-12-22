import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const apiTarget = process.env.YUNOVA_API_TARGET;
export default defineConfig({
  plugins: [react()],
  server: apiTarget ? {
    proxy: {
      "/api": { target: apiTarget, changeOrigin: false },
      "/Users": { target: apiTarget, changeOrigin: false },
    },
  } : undefined,
});
