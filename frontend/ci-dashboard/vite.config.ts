import { Buffer } from "node:buffer";
import { existsSync, readFileSync } from "node:fs";
import { env } from "node:process";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const liveSite = env.CI_DASHBOARD_LIVE_URL ?? "https://nuesslerm.github.io/mobile-learning-app/";
const recorded: Record<string, string> = { "/ci/runners/": "./src/testing/runners/" };

// Dev server only: the data files the Pages build publishes come from the live site, a recorded file of the same name winning.
function liveData(): Plugin {
  return {
    name: "ci-dashboard-live-data",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const path = new URL(req.url ?? "/", "http://dev").pathname;
        if (req.method !== "GET" || !path.endsWith(".json") || /^\/(src|node_modules|@)/.test(path)) return next();
        for (const [prefix, dir] of Object.entries(recorded)) {
          const name = path.slice(prefix.length);
          const local = fileURLToPath(new URL(`${dir}${name}`, import.meta.url));
          if (path.startsWith(prefix) && /^[\w.-]+\.json$/.test(name) && existsSync(local)) {
            res.setHeader("content-type", "application/json");
            res.end(readFileSync(local));
            return;
          }
        }
        fetch(new URL(path.slice(1), liveSite), { signal: AbortSignal.timeout(15_000) })
          .then(async (upstream) => {
            res.statusCode = upstream.status;
            res.setHeader("content-type", upstream.headers.get("content-type") ?? "application/json");
            res.end(Buffer.from(await upstream.arrayBuffer()));
          })
          .catch(next);
      });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [react(), liveData()],
  build: {
    rollupOptions: {
      input: {
        dashboard: fileURLToPath(new URL("./index.html", import.meta.url)),
        interactionMap: fileURLToPath(new URL("./interaction-map/index.html", import.meta.url)),
      },
      output: {
        manualChunks(id) {
          if (id.includes("/node_modules/echarts/") || id.includes("/node_modules/zrender/")) return "charts";
        },
      },
    },
  },
});
