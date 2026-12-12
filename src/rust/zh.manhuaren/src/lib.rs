#![no_std]

mod helper;
mod parser;

use aidoku::{
	AidokuError, Chapter, FilterValue, ImageRequestProvider, Manga, MangaPageResult, Page,
	PageContext, Result, Source,
	alloc::{String, Vec, string::ToString},
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const FILTER_SORT: [&str; 3] = ["0", "1", "2"];

struct Manhuaren;

impl Source for Manhuaren {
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
		let mut category = String::from("0");
		let mut status = String::from("0");
		let mut sort = String::from("0");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"category" => {
						category = value;
					}
					"status" => {
						status = value;
					}
					_ => {}
				},
				FilterValue::Sort { index, .. } => {
					if let Some(s) = FILTER_SORT.get(index as usize) {
						sort = (*s).to_string();
					}
				}
				_ => {}
			}
		}

		let url = if query.is_empty() {
			helper::gen_explore_url(&category, &status, &sort, page)
		} else {
			helper::gen_search_url(&query, page)
		};

		let json = helper::get_json(&url)?;
		let data = json
			.get("response")
			.ok_or_else(|| AidokuError::message("Missing response"))?;

		let (entries, has_next_page) = if query.is_empty() {
			let list = data
				.get("mangas")
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			let entries = parser::parse_manga_list(list);
			let has_more = !entries.is_empty();
			(entries, has_more)
		} else {
			let list = data
				.get("result")
				.and_then(Value::as_array)
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			let total = data.get("total").and_then(Value::as_i64).unwrap_or(0) as i32;
			(parser::parse_manga_list(list), page * 20 < total)
		};

		Ok(MangaPageResult {
			entries,
			has_next_page,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		if !needs_details && !needs_chapters {
			return Ok(manga);
		}

		let url = helper::gen_manga_details_url(&manga.key);
		let json = helper::get_json(&url)?;
		let data = json
			.get("response")
			.ok_or_else(|| AidokuError::message("Missing response"))?;

		if needs_details {
			if let Some(parsed) = parser::parse_manga(data) {
				manga.copy_from(parsed);
			}
		}

		if needs_chapters {
			manga.chapters = Some(parser::parse_chapter_list(data));
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = helper::gen_page_list_url(&manga.key, &chapter.key);
		let json = helper::get_json(&url)?;
		let data = json
			.get("response")
			.ok_or_else(|| AidokuError::message("Missing response"))?;

		Ok(parser::parse_page_list(data))
	}
}

impl ImageRequestProvider for Manhuaren {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(&url)?
			.header("X-Yq-Yqci", r#"{"le": "zh"}"#)
			.header("User-Agent", "okhttp/3.11.0")
			.header("Referer", "http://www.dm5.com/dm5api/")
			.header("ClubReferer", "http://mangaapi.manhuaren.com/"))
	}
}

register_source!(Manhuaren, ImageRequestProvider);
