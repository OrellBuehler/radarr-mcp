import { c, get, post, put, del, fail, V3 } from "../lib.mjs";

const collection = {
  id: 1, title: "Dune Collection", tmdbId: 726871, monitored: true, missingMovies: 1, qualityProfileId: 4, rootFolderPath: "/m", searchOnAdd: false,
  minimumAvailability: "released", tags: [],
  movies: [{ tmdbId: 438631, title: "Dune", year: 2021, isExisting: true, overview: "x" }, { tmdbId: 2, title: "Dune 2" }],
};

export default [
  c("list_collections", {}, [get(`${V3}/collection`, [collection, { id: 2, title: "No movies" }, { id: 3, movies: null }])]),
  c("list_collections", { include_movies: true }, [get(`${V3}/collection`, [collection, { id: 2, title: "No movies" }])]),
  c("list_collections", { include_movies: false }, [get(`${V3}/collection`, [])]),
  c("update_collections", { collection_ids: [1], monitored: true }, [put(`${V3}/collection`, [])]),
  c("update_collections", {
    collection_ids: [1, 2], monitored: false, monitor_movies: true, search_on_add: true, quality_profile_id: 4, root_folder_path: "/m", minimum_availability: "announced",
  }, [put(`${V3}/collection`, { status: 202, body: "" })], "all fields"),
  c("update_collections", { collection_ids: [1] }, [put(`${V3}/collection`, fail(400, "bad"))]),
  c("list_exclusions", {}, [get(`${V3}/exclusions/paged`, { page: 1, records: [{ id: 1, tmdbId: 5 }] })]),
  c("list_exclusions", { page: 2, page_size: 5, sort_key: "movieTitle", sort_direction: "ascending" }, [get(`${V3}/exclusions/paged`, { page: 2, records: [] })]),
  c("add_exclusion", { tmdb_id: 1, movie_title: "Dune", movie_year: 2021 }, [post(`${V3}/exclusions`, { id: 1 })]),
  c("add_exclusion", { tmdb_id: 1, movie_title: "Dune", movie_year: 2021 }, [post(`${V3}/exclusions`, fail(409, "exists"))]),
  c("remove_exclusions", { ids: [1] }, [del(`${V3}/exclusions/1`, {})]),
  c("remove_exclusions", { ids: [1, 2] }, [del(`${V3}/exclusions/bulk`, {})]),
  c("remove_exclusions", { ids: [1, 2] }, [del(`${V3}/exclusions/bulk`, fail(500, "x"))]),
];
