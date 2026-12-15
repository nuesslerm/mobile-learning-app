import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const SERVER = process.env.PERF_STREAM_URL ?? "http://127.0.0.1:8099";
const proxied = ["/poll", "/summary.json", "/export.json", "/clear"];

// The page is react-native-web: `react-native` resolves to it, and the dev server forwards the feed routes to `wf perf stream`.
export default defineConfig({
  base: "./",
  plugins: [react()],
  resolve: { alias: { "react-native": "react-native-web" }, extensions: [".web.tsx", ".web.ts", ".tsx", ".ts", ".js"] },
  server: { port: 5199, proxy: Object.fromEntries(proxied.map((route) => [route, SERVER])) },
});
