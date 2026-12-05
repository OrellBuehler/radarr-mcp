import { c, get, del, fail, V3 } from "../lib.mjs";

const file = (id, extra = {}) => ({
  id,
  movieId: id + 1,
  relativePath: `m${id}.mkv`,
  path: `/movies/m${id}.mkv`,
  size: 123456789,
  dateAdded: "2025-01-01T00:00:00Z",
  releaseGroup: "GRP",
  edition: "Extended",
  sceneName: "x",
  qualityCutoffNotMet: false,
  customFormatScore: 10,
  quality: { quality: { name: "WEBDL-2160p" } },
  languages: [{ id: 1, name: "English" }, { id: 2 }],
  mediaInfo: { resolution: "3840x2160", videoCodec: "x265", audioCodec: "EAC3", runTime: "2:00:00", audioChannels: 8 },
  ...extra,
});

export default [
  c("list_movie_files", { movie_ids: [2] }, [get(`${V3}/moviefile`, [file(1)])]),
  c("list_movie_files", {}, [get(`${V3}/moviefile`, [file(1), file(2, { mediaInfo: undefined, languages: undefined, quality: undefined }), file(3, { mediaInfo: null })])], "neither"),
  c("list_movie_files", { movie_ids: [1, 2], movie_file_ids: [5, 6] }, [get(`${V3}/moviefile`, [])]),
  c("list_movie_files", { movie_file_ids: [5] }, [get(`${V3}/moviefile`, fail(500, "err"))]),
  c("delete_movie_files", { ids: [4] }, [del(`${V3}/moviefile/4`, {})], "single"),
  c("delete_movie_files", { ids: [1, 2] }, [del(`${V3}/moviefile/bulk`, {})], "bulk"),
  c("delete_movie_files", { ids: [1, 2] }, [del(`${V3}/moviefile/bulk`, fail(404, "NotFound"))]),
  c("get_rename_preview", { movie_ids: [1, 2] }, [get(`${V3}/rename`, [{ movieId: 1, movieFileId: 2, existingPath: "a", newPath: "b" }])]),
  c("get_rename_preview", { movie_ids: [1] }, [get(`${V3}/rename`, [])]),
  c("list_manual_import_candidates", { download_id: "abc" }, [get(`${V3}/manualimport`, [{
    id: 1, path: "/dl/a.mkv", relativePath: "a.mkv", size: 5, movie: { id: 2, title: "Dune", year: 2021 },
    quality: { quality: { name: "HDTV-720p" } }, rejections: [{ reason: "Unknown movie" }, {}],
  }, { id: 2, movie: {} }, { id: 3, rejections: null }])]),
  c("list_manual_import_candidates", { folder: "/dl/x y", movie_id: 3, filter_existing_files: false }, [get(`${V3}/manualimport`, [])]),
  c("list_manual_import_candidates", {}, [get(`${V3}/manualimport`, fail(400, "bad folder"))]),
];
