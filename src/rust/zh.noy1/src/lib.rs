#![no_std]

mod helper;
mod parser;

use aidoku::{
	Chapter, FilterValue, ImageRequestProvider, Listing, ListingProvider, Manga, MangaPageResult,
	Page, PageContent, PageContext, Result, Source,
	alloc::{String, Vec, string::ToString, vec},
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const FILTER_SORT: [&str; 3] = ["bid", "views", "favorites"];

struct Noy1;

impl Source for Noy1 {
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
		let mut tag = String::new();
		let mut sort = String::from("bid");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => {
					if id == "tag" {
						tag = value;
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
			helper::explore(&tag, &sort, page)?
		} else {
			helper::search(&query, page)?
		};

		let key = if query.is_empty() && tag.is_empty() {
			"info"
		} else {
			"Info"
		};
		let list = json
			.get(key)
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);
		let total = json.get("len").and_then(Value::as_i64).unwrap_or(0) as i32;
		let has_next_page = page * 20 < total;

		Ok(MangaPageResult {
			entries: parser::parse_manga_list(list),
			has_next_page,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		if needs_details {
			let json = helper::details(&manga.key)?;
			if let Some(parsed) = parser::parse_manga(&json) {
				manga.copy_from(parsed);
			}
		}

		if needs_chapters {
			let url = helper::gen_chapter_url(&manga.key);
			manga.chapters = Some(vec![Chapter {
				key: manga.key.clone(),
				title: Some(String::from("第 1 话")),
				chapter_number: Some(1.0),
				url: Some(url),
				..Default::default()
			}]);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, _chapter: Chapter) -> Result<Vec<Page>> {
		let json = helper::details(&manga.key)?;
		let len = json.get("Len").and_then(Value::as_i64).unwrap_or(0) as i32;
		let mut pages: Vec<Page> = Vec::new();

		for index in 0..len {
			let url = helper::gen_page_url(&manga.key, index + 1);
			pages.push(Page {
				content: PageContent::url(url),
				..Default::default()
			});
		}

		Ok(pages)
	}
}

impl ListingProvider for Noy1 {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let (name, level) = match listing.id.as_str() {
			"read-day" => ("readLeaderboard", "day"),
			"read-week" => ("readLeaderboard", "week"),
			"read-month" => ("readLeaderboard", "moon"),
			"fav-day" => ("favLeaderboard", "day"),
			"fav-week" => ("favLeaderboard", "week"),
			"fav-month" => ("favLeaderboard", "moon"),
			"quality" => ("proportion", ""),
			_ => match listing.name.as_str() {
				"日阅读榜" => ("readLeaderboard", "day"),
				"周阅读榜" => ("readLeaderboard", "week"),
				"月阅读榜" => ("readLeaderboard", "moon"),
				"日收藏榜" => ("favLeaderboard", "day"),
				"周收藏榜" => ("favLeaderboard", "week"),
				"月收藏榜" => ("favLeaderboard", "moon"),
				"高质量榜" => ("proportion", ""),
				_ => return self.get_search_manga_list(None, page, Vec::new()),
			},
		};

		let json = helper::rank(name, level, page)?;
		let list = json
			.get("info")
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);
		let total = json.get("len").and_then(Value::as_i64).unwrap_or(0) as i32;
		let has_next_page = page * 20 < total;

		Ok(MangaPageResult {
			entries: parser::parse_manga_list(list),
			has_next_page,
		})
	}
}

impl ImageRequestProvider for Noy1 {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(&url)?.header("Referer", helper::WWW_URL))
	}
}

register_source!(Noy1, ListingProvider, ImageRequestProvider);
