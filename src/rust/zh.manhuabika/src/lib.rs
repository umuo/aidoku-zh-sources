#![no_std]

mod crypto;
mod helper;
mod parser;

use aidoku::{
	AidokuError, Chapter, FilterValue, Listing, ListingProvider, Manga, MangaPageResult, Page,
	Result, Source,
	alloc::{String, Vec, string::ToString},
	prelude::*,
};
use serde_json::Value;

const FILTER_SORT: [&str; 4] = ["dd", "da", "ld", "vd"];

struct ManhuaBika;

impl Source for ManhuaBika {
	fn new() -> Self {
		Self
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		let query = query.unwrap_or_default();
		let mut category = String::new();
		let mut sort = String::from("dd");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => {
					if id == "category" {
						category = value;
					}
				}
				FilterValue::Sort { index, .. } => {
					if let Some(s) = FILTER_SORT.get(index as usize) {
						sort = (*s).to_string();
					}
				}
				_ => {}
			}
		}

		let json = if query.is_empty() {
			helper::get_json(&helper::gen_explore_url(&category, &sort, page))?
		} else {
			helper::search(&query, page)?
		};

		let comics = json
			.get("data")
			.and_then(|v| v.get("comics"))
			.ok_or_else(|| AidokuError::message("Missing comics data"))?;
		let list = comics
			.get("docs")
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);

		Ok(MangaPageResult {
			entries: parser::parse_manga_list(list),
			has_next_page: parser::has_more(comics),
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		if needs_details {
			let url = helper::gen_manga_details_url(&manga.key);
			let json = helper::get_json(&url)?;
			let data = json
				.get("data")
				.ok_or_else(|| AidokuError::message("Missing details data"))?;
			if let Some(parsed) = parser::parse_manga(data) {
				manga.copy_from(parsed);
			}
		}

		if needs_chapters {
			let mut page = 1;
			let url = helper::gen_chapter_list_url(&manga.key, page);
			let json = helper::get_json(&url)?;
			let eps = json
				.get("data")
				.and_then(|v| v.get("eps"))
				.ok_or_else(|| AidokuError::message("Missing eps data"))?;
			let list = eps
				.get("docs")
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			let pages = eps.get("pages").and_then(Value::as_i64).unwrap_or(1) as i32;
			let mut chapters = parser::parse_chapter_list(&manga.key, list);

			while page < pages {
				page += 1;
				let next_url = helper::gen_chapter_list_url(&manga.key, page);
				let next_json = helper::get_json(&next_url)?;
				let next_list = next_json
					.get("data")
					.and_then(|v| v.get("eps"))
					.and_then(|v| v.get("docs"))
					.and_then(Value::as_array)
					.map(Vec::as_slice)
					.unwrap_or(&[]);
				chapters.extend(parser::parse_chapter_list(&manga.key, next_list));
			}

			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let mut page = 1;
		let url = helper::gen_page_list_url(&manga.key, &chapter.key, page);
		let json = helper::get_json(&url)?;
		let pages_obj = json
			.get("data")
			.and_then(|v| v.get("pages"))
			.ok_or_else(|| AidokuError::message("Missing pages data"))?;
		let list = pages_obj
			.get("docs")
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);
		let total_pages = pages_obj.get("pages").and_then(Value::as_i64).unwrap_or(1) as i32;
		let mut page_list = parser::parse_page_list(list);

		while page < total_pages {
			page += 1;
			let next_url = helper::gen_page_list_url(&manga.key, &chapter.key, page);
			let next_json = helper::get_json(&next_url)?;
			let next_list = next_json
				.get("data")
				.and_then(|v| v.get("pages"))
				.and_then(|v| v.get("docs"))
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			page_list.extend(parser::parse_page_list(next_list));
		}

		Ok(page_list)
	}
}

impl ListingProvider for ManhuaBika {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let mut rank_time = "";
		let mut is_random = false;
		let mut category = "";

		match listing.id.as_str() {
			"day" => {
				rank_time = "H24";
			}
			"week" => {
				rank_time = "D7";
			}
			"month" => {
				rank_time = "D30";
			}
			"random" => {
				is_random = true;
			}
			"recommend" => {
				category = "大濕推薦";
			}
			"that-day" => {
				category = "那年今天";
			}
			"everyone" => {
				category = "大家都在看";
			}
			"official" => {
				category = "官方都在看";
			}
			_ => match listing.name.as_str() {
				"日榜" => {
					rank_time = "H24";
				}
				"周榜" => {
					rank_time = "D7";
				}
				"月榜" => {
					rank_time = "D30";
				}
				"随机本子" => {
					is_random = true;
				}
				"大湿推荐" => {
					category = "大濕推薦";
				}
				"那年今天" => {
					category = "那年今天";
				}
				"大家都在看" => {
					category = "大家都在看";
				}
				"官方都在看" => {
					category = "官方都在看";
				}
				_ => return self.get_search_manga_list(None, page, Vec::new()),
			},
		}

		let url = if !rank_time.is_empty() {
			helper::gen_rank_url(rank_time)
		} else if is_random {
			helper::gen_random_url()
		} else {
			helper::gen_explore_url(category, "dd", page)
		};

		let json = helper::get_json(&url)?;
		let data = json
			.get("data")
			.ok_or_else(|| AidokuError::message("Missing listing data"))?;

		if !rank_time.is_empty() || is_random {
			let list = data
				.get("comics")
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			Ok(MangaPageResult {
				entries: parser::parse_manga_list(list),
				has_next_page: false,
			})
		} else {
			let comics = data
				.get("comics")
				.ok_or_else(|| AidokuError::message("Missing comics data"))?;
			let list = comics
				.get("docs")
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			Ok(MangaPageResult {
				entries: parser::parse_manga_list(list),
				has_next_page: parser::has_more(comics),
			})
		}
	}
}

register_source!(ManhuaBika, ListingProvider);
