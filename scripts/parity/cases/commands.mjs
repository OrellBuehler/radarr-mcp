import { c, get, post, fail, V3 } from "../lib.mjs";

const cmd = (id, extra = {}) => ({
  id, name: "MoviesSearch", commandName: "Movie Search", message: "Completed", status: "completed", result: "successful",
  queued: "q", started: "s", ended: "e", duration: "00:00:01", trigger: "manual", exception: undefined, body: { x: 1 }, ...extra,
});

export default [
  c("run_command", { name: "MoviesSearch", movie_ids: [1, 2] }, [post(`${V3}/command`, cmd(7))]),
  c("run_command", { name: "RenameFiles", movie_ids: [3], params: { files: [9] } }, [post(`${V3}/command`, cmd(8))], "singular movieId"),
  c("run_command", { name: "RescanMovie", movie_ids: [3, 4] }, [post(`${V3}/command`, cmd(8))]),
  c("run_command", { name: "RefreshMovie", movie_ids: [] }, [post(`${V3}/command`, cmd(8))], "empty ids"),
  c("run_command", { name: "RssSync", params: { name: "ResetApiKey", Name: "Restart", commandName: "Shutdown", COMMANDNAME: "x", files: [1] } }, [post(`${V3}/command`, cmd(9, { message: "", exception: "boom" }))], "params cannot override"),
  c("run_command", { name: "RssSync", params: { "2": "b", "1": "a", z: { "10": 1, "9": 2 }, f: 1.0, big: 1e21, small: 1e-7 } }, [post(`${V3}/command`, cmd(9))], "numeric keys and floats"),
  c("run_command", { name: "Backup", params: { movieIds: [5], movieId: 6 }, movie_ids: [1] }, [post(`${V3}/command`, cmd(9))], "params movieIds overridden"),
  c("run_command", { name: "CheckHealth" }, [post(`${V3}/command`, fail(400, "bad"))]),
  c("run_command", { name: "Restart" }, []),
  c("list_commands", {}, [get(`${V3}/command`, [cmd(1), cmd(2, { status: "started", result: undefined })])]),
  c("list_commands", {}, [get(`${V3}/command`, [])]),
  c("get_command", { id: 7 }, [get(`${V3}/command/7`, cmd(7))]),
  c("get_command", { id: 7 }, [get(`${V3}/command/7`, fail(404, "NotFound"))]),
];
