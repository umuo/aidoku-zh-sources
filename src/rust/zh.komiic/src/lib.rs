#![no_std]

mod helper;
mod parser;

use aidoku::{
	AidokuError, Chapter, FilterValue, ImageRequestProvider, Listing, ListingProvider, Manga,
	MangaPageResult, Page, PageContext, Result, Source,
	alloc::{String, Vec, string::ToString},
	imports::net::Request,
	prelude::*,
};

const FILTER_ORDER_BY: [&str; 3] = ["DATE_UPDATED", "VIEWS", "FAVORITE_COUNT"];

struct Komiic;

impl Source for Komiic {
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
		let mut status = String::new();
		let mut order_by = String::from("DATE_UPDATED");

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
					if let Some(order) = FILTER_ORDER_BY.get(index as usize) {
						order_by = (*order).to_string();
					}
				}
				_ => {}
			}
		}

		let body = if query.is_empty() {
			helper::gen_category_body(&category, &status, &order_by, page)
		} else {
			helper::gen_search_body(&query)
		};

		let json = helper::get_json(&body)?;
		let data = json
			.get("data")
			.ok_or_else(|| AidokuError::message("Missing GraphQL data"))?;

		let list = if query.is_empty() {
			data.get("comicByCategories")
				.and_then(|v| v.as_array())
				.map(Vec::as_slice)
				.unwrap_or(&[])
		} else {
			data.get("searchComicsAndAuthors")
				.and_then(|v| v.get("comics"))
				.and_then(|v| v.as_array())
				.map(Vec::as_slice)
				.unwrap_or(&[])
		};

		let entries = parser::parse_manga_list(list);
		let has_next_page = query.is_empty() && !entries.is_empty();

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
		if needs_details {
			let body = helper::gen_id_body(&manga.key);
			let json = helper::get_json(&body)?;
			let comic = json
				.get("data")
				.and_then(|v| v.get("comicById"))
				.ok_or_else(|| AidokuError::message("Missing comicById"))?;
			if let Some(parsed) = parser::parse_manga(comic) {
				manga.copy_from(parsed);
			}
		}

		if needs_chapters {
			let body = helper::gen_chapter_body(&manga.key);
			let json = helper::get_json(&body)?;
			let list = json
				.get("data")
				.and_then(|v| v.get("chaptersByComicId"))
				.and_then(|v| v.as_array())
				.map(Vec::as_slice)
				.unwrap_or(&[]);
			manga.chapters = Some(parser::parse_chapter_list(&manga.key, list));
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let body = helper::gen_images_body(&chapter.key);
		let json = helper::get_json(&body)?;
		let list = json
			.get("data")
			.and_then(|v| v.get("imagesByChapterId"))
			.and_then(|v| v.as_array())
			.map(Vec::as_slice)
			.unwrap_or(&[]);

		Ok(parser::parse_page_list(&manga.key, &chapter.key, list))
	}
}

impl ListingProvider for Komiic {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let (is_recent_update, order_by) = match listing.id.as_str() {
			"recent" => (true, ""),
			"month-hot" => (false, "MONTH_VIEWS"),
			"all-hot" => (false, "VIEWS"),
			_ => match listing.name.as_str() {
				"最近更新" => (true, ""),
				"本月热门" => (false, "MONTH_VIEWS"),
				"历史热门" => (false, "VIEWS"),
				_ => return self.get_search_manga_list(None, page, Vec::new()),
			},
		};

		let body = if is_recent_update {
			helper::gen_recent_update_body(page)
		} else {
			helper::gen_hot_body(order_by, page)
		};

		let json = helper::get_json(&body)?;
		let data = json
			.get("data")
			.ok_or_else(|| AidokuError::message("Missing GraphQL data"))?;

		let list = if is_recent_update {
			data.get("recentUpdate")
				.and_then(|v| v.as_array())
				.map(Vec::as_slice)
				.unwrap_or(&[])
		} else {
			data.get("hotComics")
				.and_then(|v| v.as_array())
				.map(Vec::as_slice)
				.unwrap_or(&[])
		};

		let entries = parser::parse_manga_list(list);
		let has_next_page = !entries.is_empty();

		Ok(MangaPageResult {
			entries,
			has_next_page,
		})
	}
}

impl ImageRequestProvider for Komiic {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		let cookie = helper::get_cookie();
		let mut request = Request::get(&url)?.header("Referer", &helper::gen_referer(&url));

		if !cookie.is_empty() {
			request = request.header("Cookie", &cookie);
		}

		Ok(request)
	}
}

register_source!(Komiic, ListingProvider, ImageRequestProvider);
