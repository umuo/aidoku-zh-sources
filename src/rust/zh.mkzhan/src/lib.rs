#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, Listing, ListingProvider, Manga,
	MangaPageResult, MangaStatus, Page, PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::{defaults::defaults_get, net::Request},
	prelude::*,
};
use serde_json::Value;

const WWW_URL: &str = "https://www.mkzhan.com";
const API_URL: &str = "https://comic.mkzcdn.com";
const FILTER_ORDER: [&str; 3] = ["3", "1", "2"];

fn parse_comic_list(json: &Value) -> Result<Vec<Manga>> {
	let list = json
		.get("data")
		.and_then(|d| d.get("list"))
		.and_then(Value::as_array)
		.ok_or_else(|| AidokuError::message("Missing list array"))?;
	let mut entries = Vec::new();
	for item in list {
		let Some(key) = item.get("comic_id").and_then(Value::as_str) else {
			continue;
		};
		let cover = item
			.get("cover")
			.and_then(Value::as_str)
			.filter(|s| !s.is_empty())
			.map(ToString::to_string);
		let title = item
			.get("title")
			.and_then(Value::as_str)
			.unwrap_or_default()
			.to_string();
		entries.push(Manga {
			key: key.to_string(),
			cover,
			title,
			..Default::default()
		});
	}
	Ok(entries)
}

struct Mkzhan;

impl Source for Mkzhan {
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
		let mut theme_id = String::from("0");
		let mut finish = String::new();
		let mut audience = String::new();
		let mut copyright = String::new();
		let mut free = String::new();
		let mut order = String::from("3");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"theme_id" => {
						if !value.is_empty() {
							theme_id = value;
						}
					}
					"finish" => {
						finish = value;
					}
					"audience" => {
						audience = value;
					}
					"copyright" => {
						copyright = value;
					}
					"free" => {
						free = value;
					}
					_ => continue,
				},
				FilterValue::Sort { index, .. } => {
					if let Some(o) = FILTER_ORDER.get(index as usize) {
						order = (*o).to_string();
					}
				}
				_ => continue,
			}
		}

		let url = if query.is_empty() {
			let mut base = format!(
				"{API_URL}/search/filter/?theme_id={theme_id}&order={order}&page_num={page}&page_size=15"
			);
			if !finish.is_empty() {
				base.push_str(&format!("&finish={finish}"));
			}
			if !audience.is_empty() {
				base.push_str(&format!("&audience={audience}"));
			}
			if !copyright.is_empty() {
				base.push_str(&format!("&copyright={copyright}"));
			}
			if !free.is_empty() {
				base.push_str(&format!("&{free}"));
			}
			base
		} else {
			format!(
				"{API_URL}/search/keyword/?keyword={}&page_num={page}&page_size=20",
				encode_uri(query.as_str())
			)
		};

		let json: Value = Request::get(&url)?.json_owned()?;
		let entries = parse_comic_list(&json)?;
		Ok(MangaPageResult {
			entries,
			has_next_page: true,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		let id = manga.key.clone();
		if needs_details {
			let url = format!("{WWW_URL}/{id}/");
			let html = Request::get(&url)?.html()?;
			manga.cover = html
				.select_first(".de-info__cover>img")
				.and_then(|node| node.attr("data-src"))
				.map(|s| s.replace("!cover-400", ""))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first(".j-comic-title")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let authors: Vec<String> = html
				.select(".comic-author>.name>a")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = html
				.select_first(".intro-total")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select_first(".comic-status>span:nth-child(1)>b")
				.and_then(|node| node.text())
				.map(|text| {
					text.split(' ')
						.map(|part| part.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match html
				.select_first(".de-chapter__title>span:nth-child(1)")
				.and_then(|node| node.text())
				.as_deref()
			{
				Some("连载") => MangaStatus::Ongoing,
				Some("完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			let url = format!("{API_URL}/chapter/v1/?comic_id={id}");
			let json: Value = Request::get(&url)?.json_owned()?;
			let list = json
				.get("data")
				.and_then(Value::as_array)
				.ok_or_else(|| AidokuError::message("Missing chapters data"))?;
			let mut chapters = Vec::new();
			for (index, item) in list.iter().enumerate() {
				let Some(chapter_id) = item.get("chapter_id").and_then(Value::as_str) else {
					continue;
				};
				let title = item
					.get("title")
					.and_then(Value::as_str)
					.map(ToString::to_string);
				chapters.push(Chapter {
					url: Some(format!("{WWW_URL}/{id}/{chapter_id}.html")),
					key: chapter_id.to_string(),
					title,
					chapter_number: Some((index + 1) as f32),
					..Default::default()
				});
			}
			chapters.reverse();
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let uid = defaults_get::<String>("uid").unwrap_or_default();
		let sign = defaults_get::<String>("sign").unwrap_or_default();
		let url = format!(
			"{API_URL}/chapter/content/v1/?comic_id={}&chapter_id={}&format=1&quality=1&type=1&uid={uid}&sign={sign}",
			manga.key, chapter.key
		);
		let json: Value = Request::get(&url)?.json_owned()?;
		let list = json
			.get("data")
			.and_then(|d| d.get("page"))
			.and_then(Value::as_array)
			.ok_or_else(|| AidokuError::message("Missing page array"))?;
		let mut pages = Vec::new();
		for item in list {
			if let Some(image_url) = item.get("image").and_then(Value::as_str) {
				pages.push(Page {
					content: PageContent::url(image_url),
					..Default::default()
				});
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for Mkzhan {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let name = match listing.name.as_str() {
			"人气榜" => "popular",
			"收藏榜" => "collection",
			"新作榜" => "latest",
			"上升榜" => "ascension",
			"月票榜" => "ticket",
			"打赏榜" => "gratuity",
			"评分榜" => "score",
			"付费榜" => "popular/pay",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{API_URL}/top/{name}/?type=1&page_num={page}&page_size=10");
		let json: Value = Request::get(&url)?.json_owned()?;
		let entries = parse_comic_list(&json)?;
		Ok(MangaPageResult {
			entries,
			has_next_page: true,
		})
	}
}

register_source!(Mkzhan, ListingProvider);
