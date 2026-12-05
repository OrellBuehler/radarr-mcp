export const c = (tool, args, routes = [], label) => ({ tool, args, routes, label });
export const route = (method, path, response) => ({ method, path, response });
export const get = (path, response) => route("GET", path, response);
export const post = (path, response) => route("POST", path, response);
export const put = (path, response) => route("PUT", path, response);
export const del = (path, response) => route("DELETE", path, response);
export const seq = (method, path, ...responses) => ({ method, path, responses });
export const fail = (status, body = "boom") => ({ status, body, type: "text/plain" });
export const V3 = "/api/v3";

export const movie = (id, extra = {}) => ({
  id,
  title: `Movie ${id}`,
  originalTitle: `Original ${id}`,
  year: 2000 + id,
  tmdbId: 1000 + id,
  imdbId: `tt${id}`,
  status: "released",
  monitored: id % 2 === 1,
  hasFile: id % 2 === 1,
  isAvailable: true,
  sizeOnDisk: id % 2 === 1 ? 1234567 * id : 0,
  path: `/movies/Movie ${id}`,
  rootFolderPath: "/movies",
  qualityProfileId: 4 + (id % 2),
  minimumAvailability: "released",
  tags: id % 3 === 0 ? [2, 3] : [],
  added: "2025-01-01T00:00:00Z",
  runtime: 100 + id,
  studio: "Studio",
  genres: ["Drama", "Sci-Fi"],
  overview: "o".repeat(400),
  inCinemas: "2020-01-01T00:00:00Z",
  digitalRelease: "2020-03-01T00:00:00Z",
  images: [{ coverType: "poster", url: "/x.jpg" }],
  movieFile: id % 2 === 1 ? { id: id * 10, size: 99, quality: { quality: { id: 7, name: "Bluray-1080p" } } } : undefined,
  ...extra,
});

export const queueItem = (id, extra = {}) => ({
  id,
  movieId: id + 1,
  title: `release.${id}`,
  status: "downloading",
  trackedDownloadStatus: "warning",
  trackedDownloadState: "importPending",
  errorMessage: id === 2 ? "bad" : undefined,
  statusMessages: [{ title: "t", messages: ["no files found", "sample"] }, { title: "u" }],
  size: 1000,
  sizeleft: 400.5,
  timeleft: "00:10:00",
  estimatedCompletionTime: "2026-01-01T00:00:00Z",
  protocol: "torrent",
  downloadClient: "qbit",
  indexer: "idx",
  downloadId: "abc",
  outputPath: "/dl",
  quality: { quality: { name: "WEBDL-2160p" } },
  movie: movie(id),
  ...extra,
});

export const release = (n, extra = {}) => ({
  guid: `g${n}`,
  title: `Rel ${n}`,
  indexerId: 2,
  indexer: "nzbgeek",
  size: 5000000000,
  age: 3,
  seeders: 10,
  leechers: 2,
  protocol: n % 2 ? "torrent" : "usenet",
  quality: { quality: { name: "Bluray-1080p" } },
  customFormatScore: 100,
  languages: [{ id: 1, name: "English" }, { id: 2 }],
  approved: n % 3 !== 0,
  rejected: n % 3 === 0,
  rejections: n % 3 === 0 ? ["too small"] : [],
  downloadAllowed: true,
  publishDate: "2026-01-01T00:00:00Z",
  downloadUrl: "https://indexer.example/dl?apikey=k1",
  ...extra,
});

export const paged = (records, extra = {}) => ({
  page: 1,
  pageSize: 20,
  totalRecords: records.length,
  sortKey: "date",
  sortDirection: "descending",
  records,
  ...extra,
});
