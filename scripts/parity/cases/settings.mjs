import { c, get, post, put, del, fail, V3 } from "../lib.mjs";

const profile = (id, extra = {}) => ({
  id, name: `P${id}`, upgradeAllowed: true, cutoff: 7, minFormatScore: 0, cutoffFormatScore: 10000, minUpgradeFormatScore: 1,
  items: [
    { allowed: true, quality: { id: 7, name: "Bluray-1080p" } },
    { allowed: false, quality: { id: 3, name: "WEBDL-480p" } },
    { allowed: true, name: "Group", items: [{ allowed: true, quality: { id: 9, name: "x" } }] },
    { allowed: true },
  ],
  formatItems: [{ format: 1, name: "Tier 01", score: 1800 }, { format: 34, name: "x265", score: 500 }],
  ...extra,
});

const echo = (path, base) => ({
  method: "PUT",
  path,
  response: base,
});

export default [
  c("list_quality_profiles", {}, [get(`${V3}/qualityprofile`, [profile(4), profile(5, { cutoff: 99, upgradeAllowed: undefined })])]),
  c("list_quality_profiles", {}, [get(`${V3}/qualityprofile`, [])]),
  c("get_quality_profile", { id: 4 }, [get(`${V3}/qualityprofile/4`, profile(4))]),
  c("get_quality_profile", { id: 4 }, [get(`${V3}/qualityprofile/4`, fail(404, "NotFound"))]),
  c("list_root_folders", {}, [get(`${V3}/rootfolder`, [{ id: 1, path: "/movies", accessible: true, freeSpace: 5e11, unmappedFolders: [{ name: "a" }, { name: "b" }] }, { id: 2, path: "/x", unmappedFolders: null }])]),
  c("list_tags", {}, [get(`${V3}/tag`, [{ id: 1, label: "4k" }])]),
  c("list_tags", { details: true }, [get(`${V3}/tag/detail`, [{ id: 1, label: "4k", movieIds: [1] }])]),
  c("list_tags", { details: false }, [get(`${V3}/tag`, [])]),
  c("create_tag", { label: "4k" }, [post(`${V3}/tag`, { id: 1, label: "4k" })]),
  c("create_tag", { label: "4k" }, [post(`${V3}/tag`, fail(400, "dup"))]),
  c("update_tag", { id: 3, label: "kids" }, [put(`${V3}/tag/3`, { id: 3, label: "kids" })]),
  c("delete_tag", { id: 3 }, [del(`${V3}/tag/3`, { status: 200, body: "" })]),
  c("delete_tag", { id: 3 }, [del(`${V3}/tag/3`, fail(404, "NotFound"))]),
  c("list_custom_formats", {}, [get(`${V3}/customformat`, [{ id: 1, name: "x", specifications: [] }])]),
  c("create_custom_format", { name: "x265", specifications: [{ name: "HEVC", implementation: "ReleaseTitleSpecification", value: "x265" }] }, [post(`${V3}/customformat`, { id: 60 })]),
  c("create_custom_format", {
    name: "res", include_when_renaming: true,
    specifications: [
      { name: "a", implementation: "ResolutionSpecification", value: 2160, negate: true, required: false },
      { name: "b", implementation: "SourceSpecification", value: 7.5, negate: false, required: true },
      { name: "c", implementation: "X", value: "", extra: 1 },
    ],
  }, [post(`${V3}/customformat`, { id: 61 })], "all fields"),
  c("create_custom_format", { name: "x", specifications: [{ name: "a", implementation: "b", value: "v" }] }, [post(`${V3}/customformat`, fail(400, "bad"))]),
  c("set_format_scores", {
    profile_id: 7, scores: [{ format_id: 34, score: 3000 }, { format_id: 60, score: 100 }], min_upgrade_format_score: 10,
  }, [get(`${V3}/qualityprofile/7`, profile(7)), echo(`${V3}/qualityprofile/7`, profile(7, { formatItems: [{ format: 34, name: "x265", score: 3000 }, { format: 60, score: 100 }, { format: 1, score: 5 }], minUpgradeFormatScore: 10 }))]),
  c("set_format_scores", {
    profile_id: 7, scores: [], upgrade_allowed: false, min_format_score: -5, cutoff_format_score: 20, min_upgrade_format_score: 3,
  }, [get(`${V3}/qualityprofile/7`, profile(7, { formatItems: undefined })), put(`${V3}/qualityprofile/7`, profile(7, { formatItems: undefined }))], "all settings"),
  c("set_format_scores", { profile_id: 7, scores: [{ format_id: 1, score: 1 }] }, [get(`${V3}/qualityprofile/7`, profile(7)), put(`${V3}/qualityprofile/7`, fail(400, "bad"))]),
  c("set_format_scores", { profile_id: 7, scores: [{ format_id: 1, score: 1 }] }, [get(`${V3}/qualityprofile/7`, fail(404, "NotFound"))]),
  c("list_quality_definitions", {}, [get(`${V3}/qualitydefinition`, [{ id: 1, title: "Bluray-1080p", weight: 1, minSize: 5, maxSize: 100, preferredSize: 50, quality: { id: 7, name: "Bluray-1080p", source: "bluray", resolution: 1080 } }, { id: 2 }])]),
  c("list_languages", {}, [get(`${V3}/language`, [{ id: 1, name: "English" }])]),
  ...["naming", "mediamanagement", "ui", "host", "downloadclient", "indexer", "importlist", "metadata"].map((s) =>
    c("get_config", { section: s }, [get(`${V3}/config/${s}`, {
      id: 1, port: 7878, username: "admin", password: "hunter2", apiKey: "0123456789abcdef0123456789abcdef", sslCertPassword: "certpass",
      proxyHostname: "proxy.local", proxyUsername: "pu", applicationUrl: "https://user:pw@media.example.com/radarr", urlBase: "",
      renameMovies: true, nested: { accessToken: "t", list: ["https://a:b@h/", "x?token=1&q=2", { secret: "s", ok: [1, null, "https://h/feed/abcdefghijklmnopqrstuvwxyz012345"] }] },
      nothing: null, empty: "", num: 1.5,
    })], s)),
  c("get_config", { section: "host" }, [get(`${V3}/config/host`, fail(401, "no"))]),
  c("get_config", { section: "naming" }, [get(`${V3}/config/naming`, [{ apiKey: "k" }, "x"])], "array body"),
  c("get_config", { section: "naming" }, [get(`${V3}/config/naming`, "plain text")], "text body"),
  c("get_naming_examples", {}, [get(`${V3}/config/naming/examples`, { singleMovieExample: "x" })]),
];
