import { c, get, fail, paged, V3 } from "../lib.mjs";

export default [
  c("get_system_status", {}, [get(`${V3}/system/status`, { version: "5.0.0", branch: "develop", appData: "/config" })]),
  c("get_system_status", {}, [get(`${V3}/system/status`, fail(401, "Invalid API Key"))]),
  c("get_health", {}, [get(`${V3}/health`, [{ source: "IndexerCheck", type: "warning", message: "m", wikiUrl: "u" }])]),
  c("get_health", {}, [get(`${V3}/health`, [])]),
  c("get_disk_space", {}, [get(`${V3}/diskspace`, [{ path: "/", freeSpace: 1, totalSpace: 2 }])]),
  c("list_tasks", {}, [get(`${V3}/system/task`, [{ id: 1, name: "RSS", interval: 15 }])]),
  c("get_updates", {}, [get(`${V3}/update`, [{ version: "5.1", changes: { new: ["x"] } }])]),
  c("get_updates", {}, [get(`${V3}/update`, fail(500, "x"))]),
  c("get_logs", { level: "error" }, [get(`${V3}/log`, paged([{ id: 1, time: "t", level: "error", logger: "l", message: "m", method: "x", exception: "e", exceptionType: "T" }]))]),
  c("get_logs", {}, [get(`${V3}/log`, paged([]))], "defaults"),
  c("get_logs", { page: 2, page_size: 5, level: "trace", sort_direction: "ascending" }, [get(`${V3}/log`, paged([]))]),
];
