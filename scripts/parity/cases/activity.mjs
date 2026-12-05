import { c, get, post, del, fail, paged, movie, V3 } from "../lib.mjs";

const hist = (id, extra = {}) => ({
  id, movieId: 1, eventType: "grabbed", sourceTitle: "release.title", date: "2026-01-01T00:00:00Z", downloadId: "dl1",
  quality: { quality: { name: "Bluray-1080p" } }, customFormatScore: 1,
  data: { indexer: "nzbgeek", downloadClient: "sab", nzbInfoUrl: "http://x", reason: "r", message: "m", droppedPath: "/a", importedPath: "/b" },
  movie: movie(1),
  ...extra,
});

export default [
  c("get_calendar", { start: "2026-01-01", end: "2026-02-01" }, [get(`${V3}/calendar`, [movie(1), movie(2, { digitalRelease: undefined })])]),
  c("get_calendar", {}, [get(`${V3}/calendar`, [])], "defaults"),
  c("get_calendar", { unmonitored: true, tags: "1,2" }, [get(`${V3}/calendar`, [])]),
  c("get_calendar", { unmonitored: false }, [get(`${V3}/calendar`, fail(500, "x"))]),
  c("get_history", {}, [get(`${V3}/history`, paged([hist(3), hist(4, { data: undefined, movie: undefined, downloadId: "" })]))], "defaults"),
  c("get_history", {
    page: 2, page_size: 5, sort_key: "id", sort_direction: "ascending", event_type: ["grabbed", "downloadFailed"], movie_ids: [1, 2], download_id: "abc",
  }, [get(`${V3}/history`, paged([]))], "all options"),
  c("get_history", {}, [get(`${V3}/history`, fail(401, "no"))]),
  c("get_movie_history", { movie_id: 4, event_type: "downloadFailed" }, [get(`${V3}/history/movie`, [hist(1)])]),
  c("get_movie_history", { movie_id: 4 }, [get(`${V3}/history/movie`, [])]),
  c("mark_history_failed", { id: 12 }, [post(`${V3}/history/failed/12`, {})]),
  c("mark_history_failed", { id: 12 }, [post(`${V3}/history/failed/12`, fail(404, "NotFound"))]),
  c("get_wanted", { kind: "cutoff", page_size: 5 }, [get(`${V3}/wanted/cutoff`, paged([movie(1)]))]),
  c("get_wanted", { kind: "missing" }, [get(`${V3}/wanted/missing`, paged([movie(2)]))]),
  c("get_wanted", { kind: "missing", page: 3, sort_key: "title", sort_direction: "descending", monitored: false }, [get(`${V3}/wanted/missing`, paged([]))], "all options"),
  c("get_wanted", { kind: "missing" }, [get(`${V3}/wanted/missing`, fail(500, "x"))]),
  c("get_blocklist", {}, [get(`${V3}/blocklist`, paged([{ id: 1, movieId: 2, sourceTitle: "s", date: "d", protocol: "usenet", indexer: "i", message: "m", quality: { quality: { name: "q" } }, extra: 1 }]))], "defaults"),
  c("get_blocklist", { page: 2, page_size: 3, sort_key: "id", sort_direction: "ascending", movie_ids: [1] }, [get(`${V3}/blocklist`, paged([]))]),
  c("remove_blocklist_items", { ids: [1] }, [del(`${V3}/blocklist/1`, {})]),
  c("remove_blocklist_items", { ids: [1, 2] }, [del(`${V3}/blocklist/bulk`, {})]),
  c("remove_blocklist_items", { ids: [1, 2] }, [del(`${V3}/blocklist/bulk`, fail(400, "bad"))]),
];
