import { defineConfig } from "vitest/config";
import solid from "vite-plugin-solid";

const server = process.env.CASHCALIBUR_SERVER ?? "http://127.0.0.1:8080";

export default defineConfig({
  plugins: [solid()],
  server: { proxy: { "/api": server } },
  build: { chunkSizeWarningLimit: 1500 },
  test: { environment: "node", setupFiles: "src/test-setup.ts" },
});
