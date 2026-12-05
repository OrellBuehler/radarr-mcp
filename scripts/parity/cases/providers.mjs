import { c, get, post, fail, movie, V3 } from "../lib.mjs";

const indexers = [
  {
    id: 1, name: "NZBgeek", implementation: "Newznab", protocol: "usenet", priority: 25, enableRss: true, enableAutomaticSearch: false, tags: [1],
    fields: [
      { name: "baseUrl", value: "https://api.nzbgeek.info" },
      { name: "apiKey", value: "supersecret", privacy: "apiKey" },
      { name: "vipExpiration", value: "" },
      { name: "nothing", value: null },
      { name: "categories", value: [2000, 2040] },
      { name: "flag", value: false },
      { name: "pw", value: "p", privacy: "password" },
      { name: "plain", value: "x", privacy: "normal" },
    ],
  },
  {
    id: 2, name: "Tracker", implementation: "TorrentRssIndexer", tags: [],
    fields: [
      { name: "baseUrl", value: "https://tracker.example/rss?passkey=abc123&cat=movies" },
      { name: "feedUrl", value: "https://bob:pw@tracker.example/feed?apikey=k1&token=t1" },
      { name: "rssUrl", value: "https://tracker.example/rss/0123456789abcdef0123456789abcdef/movies" },
      { name: "passkey", value: "abc123" },
      { name: "rssPasskey", value: "def456" },
      { name: "cookie", value: "uid=1; pass=xyz" },
      { name: "minimumSeeders", value: 1 },
      { name: "list", value: ["http://u:p@h/x", "y"] },
      { name: "obj", value: { apiKey: "k", n: 1 } },
    ],
  },
  { id: 3, name: "NoFields" },
  { id: 4, name: "Zero", fields: [{ name: 0, value: "x" }, { name: "n", value: 0 }] },
];

const notifications = [
  {
    id: 3, name: "Discord", implementation: "Discord", onGrab: true, onDownload: false, onMovieDelete: true,
    fields: [
      { name: "webHookUrl", value: "https://discord.com/api/webhooks/1/abcDEF" },
      { name: "url", value: "https://hooks.example.com/services/T0/B0/xyz" },
      { name: "host", value: "https://plex.local:32400" },
      { name: "hostSlash", value: "https://plex.local:32400/" },
      { name: "bare", value: "https://plex.local" },
      { name: "headers", value: [{ key: "Authorization", value: "Bearer s3cr3t" }] },
      { name: "username", value: "Radarr" },
      { name: "path", value: "/some/path" },
      { name: "num", value: 5 },
      { name: "feed", value: "ftp://h/a?x=1" },
    ],
  },
];

const T = (path, id, provider) => [get(`${V3}/${path}/${id}`, provider), post(`${V3}/${path}/test`, {})];

export default [
  c("list_indexers", {}, [get(`${V3}/indexer`, indexers)]),
  c("list_indexers", {}, [get(`${V3}/indexer`, [])]),
  c("list_indexers", {}, [get(`${V3}/indexer`, fail(500, "x"))]),
  c("test_indexers", {}, [post(`${V3}/indexer/testall`, [{ id: 1, isValid: true }])]),
  c("test_indexers", { id: 2 }, T("indexer", 2, { id: 2, name: "x" })),
  c("test_indexers", { id: 2 }, [get(`${V3}/indexer/2`, { id: 2 }), post(`${V3}/indexer/test`, fail(400, '[{"errorMessage":"unreachable"}]'))], "test fails"),
  c("test_indexers", { id: 0 }, [get(`${V3}/indexer/0`, fail(404, "NotFound"))], "id zero"),
  c("list_download_clients", {}, [get(`${V3}/downloadclient`, [{ id: 1, name: "qbit", implementation: "QBittorrent", protocol: "torrent", priority: 1, enable: true, removeCompletedDownloads: true, removeFailedDownloads: false, fields: [{ name: "host", value: "h" }, { name: "password", value: "p" }, { name: "category", value: "radarr" }] }])]),
  c("test_download_clients", {}, [post(`${V3}/downloadclient/testall`, [])]),
  c("test_download_clients", { id: 1 }, T("downloadclient", 1, { id: 1 })),
  c("list_import_lists", {}, [get(`${V3}/importlist`, [{ id: 1, name: "Trakt", implementation: "TraktList", enabled: true, enableAuto: true, monitor: "movieOnly", rootFolderPath: "/m", qualityProfileId: 4, minimumAvailability: "released", searchOnAdd: false, listType: "trakt", fields: [{ name: "accessToken", value: "t" }, { name: "listname", value: "x" }] }])]),
  c("test_import_lists", {}, [post(`${V3}/importlist/testall`, [])]),
  c("test_import_lists", { id: 9 }, T("importlist", 9, { id: 9 })),
  c("discover_movies", { include_trending: true, limit: 1 }, [get(`${V3}/importlist/movie`, [{ ...movie(1), isExisting: false, isExcluded: true, lists: [1] }, movie(2)])]),
  c("discover_movies", {}, [get(`${V3}/importlist/movie`, [movie(1), movie(2)])], "defaults"),
  c("discover_movies", { include_recommendations: true, include_trending: false, include_popular: true }, [get(`${V3}/importlist/movie`, [])]),
  c("discover_movies", { limit: 1 }, [get(`${V3}/importlist/movie`, fail(500, "x"))]),
  c("list_notifications", {}, [get(`${V3}/notification`, notifications)]),
  c("list_remote_path_mappings", {}, [get(`${V3}/remotepathmapping`, [{ id: 1, host: "h", remotePath: "/a", localPath: "/b" }])]),
  c("list_remote_path_mappings", {}, [get(`${V3}/remotepathmapping`, [])]),
];
