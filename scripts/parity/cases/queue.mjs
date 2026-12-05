import { c, get, post, del, fail, paged, queueItem, V3 } from "../lib.mjs";

export default [
  c("get_queue", { movie_ids: [1, 2], status: ["downloading", "paused"] }, [get(`${V3}/queue`, paged([queueItem(1), queueItem(2)]))]),
  c("get_queue", {}, [get(`${V3}/queue`, paged([]))], "defaults"),
  c("get_queue", {
    page: 2, page_size: 5, sort_key: "timeleft", sort_direction: "ascending", protocol: "usenet", include_unknown_movie_items: false,
  }, [get(`${V3}/queue`, paged([queueItem(3, { movie: undefined, quality: undefined, statusMessages: undefined })]))], "all options"),
  c("get_queue", {}, [get(`${V3}/queue`, fail(500, "x"))]),
  c("get_queue_status", {}, [get(`${V3}/queue/status`, { totalCount: 1, errors: false })]),
  c("remove_queue_items", { ids: [5], blocklist: true }, [del(`${V3}/queue/5`, {})], "single"),
  c("remove_queue_items", { ids: [5, 6] }, [del(`${V3}/queue/bulk`, {})], "bulk"),
  c("remove_queue_items", { ids: [5], remove_from_client: true, skip_redownload: true, change_category: true }, [del(`${V3}/queue/5`, { status: 204 })], "all flags"),
  c("remove_queue_items", { ids: [5, 6], change_category: false }, [del(`${V3}/queue/bulk`, fail(404, "NotFound"))]),
  c("grab_queue_items", { ids: [1] }, [post(`${V3}/queue/grab/1`, {})], "single"),
  c("grab_queue_items", { ids: [1, 2] }, [post(`${V3}/queue/grab/bulk`, {})]),
  c("grab_queue_items", { ids: [1, 2] }, [post(`${V3}/queue/grab/bulk`, fail(400, "bad"))]),
];
