import { c, get, post, fail, release, V3 } from "../lib.mjs";

const R = [get(`${V3}/release`, [release(1), release(2), release(3), release(4)])];

export default [
  c("search_releases", { movie_id: 3, include_rejected: false }, R),
  c("search_releases", { movie_id: 3 }, R, "defaults"),
  c("search_releases", { movie_id: 3, include_rejected: true, limit: 2 }, R),
  c("search_releases", { movie_id: 3, limit: 100 }, R, "limit above count"),
  c("search_releases", { movie_id: 3 }, [get(`${V3}/release`, [])]),
  c("search_releases", { movie_id: 3 }, [get(`${V3}/release`, fail(500, "indexer failure"))]),
  c("grab_release", { guid: "g", indexer_id: 2 }, [post(`${V3}/release`, release(1))]),
  c("grab_release", { guid: "g", indexer_id: 2, movie_id: 4 }, [post(`${V3}/release`, {})], "with movie"),
  c("grab_release", { guid: "g", indexer_id: 2 }, [post(`${V3}/release`, fail(404, "release not cached"))]),
  c("parse_release_title", { title: "Dune 2021 2160p" }, [get(`${V3}/parse`, { title: "x", parsedMovieInfo: { movieTitles: ["Dune"] } })]),
  c("parse_release_title", { title: "Odd & weird/title?=#%é~*'()!" }, [get(`${V3}/parse`, {})], "special chars"),
  c("parse_release_title", { title: "x" }, [get(`${V3}/parse`, fail(400, "bad"))]),
];
