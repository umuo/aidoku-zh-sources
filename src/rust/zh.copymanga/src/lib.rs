#![no_std]

mod crypto;
mod helper;
mod parser;

use aidoku::{
	Chapter, ContentRating, FilterValue, Listing, ListingProvider, Manga, MangaPageResult,
	MangaStatus, Page, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	imports::html::Html,
	prelude::*,
};
use serde_json::Value;

const FILTER_ORDERING: [&str; 2] = ["popular", "datetime_updated"];

struct CopyManga;

impl Source for CopyManga {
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
		let mut theme = String::new();
		let mut top = String::new();
		let mut ordering = String::new();

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"theme" => {
						theme = value;
					}
					"top" => {
						top = value;
					}
					_ => {}
				},
				FilterValue::Sort {
					index, ascending, ..
				} => {
					if let Some(order) = FILTER_ORDERING.get(index as usize) {
						ordering.clear();
						if !ascending {
							ordering.push('-');
						}
						ordering.push_str(order);
					}
				}
				_ => {}
			}
		}

		let url = if query.is_empty() {
			helper::gen_explore_url(&theme, &top, &ordering, page)
		} else {
			helper::gen_search_url(&query, page)
		};

		let json = helper::get_json(&url)?;
		let data = json.get("results").ok_or_else(helper::decode_error)?;
		let list = data
			.get("list")
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);

		Ok(MangaPageResult {
			entries: parser::parse_manga_list(list),
			has_next_page: parser::has_more(data),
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

		let manga_url = helper::gen_manga_url(&manga.key);
		let text = helper::get_text(&manga_url)?;

		if needs_details {
			let html = Html::parse_with_url(&text, &manga_url)?;
			let cover = html
				.select_first(".comicParticulars-left-img>img")
				.and_then(|node| node.attr("data-src"))
				.filter(|s| !s.is_empty());
			let title = html
				.select_first("h6")
				.and_then(|node| node.text())
				.unwrap_or_default();
			let authors: Vec<String> = html
				.select(".comicParticulars-right-txt>a")
				.map(|nodes| {
					nodes
						.filter_map(|node| node.text())
						.map(|s| s.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			let description = html
				.select_first(".intro")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(".comicParticulars-tag>a")
				.map(|nodes| {
					nodes
						.filter_map(|node| node.text())
						.map(|s| s.replace('#', "").trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			let full_title = html
				.select_first("title")
				.and_then(|node| node.text())
				.unwrap_or_default();
			let status = if full_title.contains("連載中") {
				MangaStatus::Ongoing
			} else if full_title.contains("已完結") {
				MangaStatus::Completed
			} else {
				MangaStatus::Unknown
			};

			manga.copy_from(Manga {
				key: manga.key.clone(),
				title,
				cover,
				authors: (!authors.is_empty()).then_some(authors),
				description,
				url: Some(manga_url.clone()),
				tags: (!tags.is_empty()).then_some(tags),
				status,
				content_rating: ContentRating::Safe,
				viewer: Viewer::RightToLeft,
				..Default::default()
			});
		}

		if needs_chapters {
			let key = helper::chapter_key(&text, "ccx")?;
			let url = helper::gen_chapter_list_url(&manga.key);
			let json = helper::get_json(&url)?;
			let encrypted = json
				.get("results")
				.and_then(Value::as_str)
				.ok_or_else(helper::decode_error)?;
			let decrypted = helper::decrypt(encrypted, &key)?;
			let data: Value =
				serde_json::from_str(&decrypted).map_err(|_| helper::decode_error())?;

			let chapters = parser::parse_chapter_list(&data);
			if chapters.is_empty() {
				return Err(helper::decode_error());
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = helper::gen_page_list_url(&manga.key, &chapter.key);
		let text = helper::get_text(&url)?;
		let key = helper::chapter_key(&text, "ccy")?;
		let encrypted = text
			.split_once("contentKey=\"")
			.and_then(|(_, rest)| rest.split_once('"'))
			.map(|(value, _)| value)
			.ok_or_else(helper::decode_error)?;
		let decrypted = helper::decrypt(encrypted, &key)?;
		let data: Value = serde_json::from_str(&decrypted).map_err(|_| helper::decode_error())?;
		let list = data.as_array().ok_or_else(helper::decode_error)?;

		let pages = parser::parse_page_list(list);
		if pages.is_empty() {
			return Err(helper::decode_error());
		}
		Ok(pages)
	}
}

impl ListingProvider for CopyManga {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let url = match listing.id.as_str() {
			"day" => helper::gen_rank_url("day", page),
			"week" => helper::gen_rank_url("week", page),
			"month" => helper::gen_rank_url("month", page),
			"total" => helper::gen_rank_url("total", page),
			"recs" => helper::gen_recs_url(page),
			"newest" => helper::gen_newest_url(page),
			_ => match listing.name.as_str() {
				"日榜" => helper::gen_rank_url("day", page),
				"周榜" => helper::gen_rank_url("week", page),
				"月榜" => helper::gen_rank_url("month", page),
				"总榜" => helper::gen_rank_url("total", page),
				"编辑推荐" => helper::gen_recs_url(page),
				"全新上架" => helper::gen_newest_url(page),
				_ => return self.get_search_manga_list(None, page, Vec::new()),
			},
		};

		let json = helper::get_json(&url)?;
		let data = json.get("results").ok_or_else(helper::decode_error)?;
		let list = data
			.get("list")
			.and_then(Value::as_array)
			.map(Vec::as_slice)
			.unwrap_or(&[]);

		Ok(MangaPageResult {
			entries: parser::parse_manga_list(list),
			has_next_page: parser::has_more(data),
		})
	}
}

register_source!(CopyManga, ListingProvider);
