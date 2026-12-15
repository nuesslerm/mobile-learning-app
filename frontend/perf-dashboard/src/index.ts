import { createElement } from "react";
import { AppRegistry } from "react-native";
import { httpFeed } from "./adapters/httpFeed";
import { Dashboard } from "./adapters/ui/Dashboard";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

const feed = httpFeed();
AppRegistry.registerComponent("PerfDashboard", () => () => createElement(Dashboard, { feed }));
AppRegistry.runApplication("PerfDashboard", { rootTag: root as never, initialProps: {} });
