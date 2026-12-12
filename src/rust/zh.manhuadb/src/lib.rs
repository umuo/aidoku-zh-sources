#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, Manga, MangaPageResult, MangaStatus, Page,
	PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use base64::{Engine, engine::general_purpose};
use serde_json::Value;

const WWW_URL: &str = "https://www.manhuadb.com";
const STATIC_URL: &str = "https://i2.manhuadb.com/static";

fn handle_cover(cover: String) -> Option<String> {
	if cover.is_empty() {
		return None;
	}
	if cover.starts_with("https") || cover.starts_with("http") {
		Some(cover)
	} else {
		Some(format!("{WWW_URL}{cover}"))
	}
}

struct ManhuaDb;

impl Source for ManhuaDb {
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
		let mut region = String::new();
		let mut audience = String::new();
		let mut status = String::new();
		let mut category = String::new();

		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				match id.as_str() {
					"region" => {
						region = value;
					}
					"audience" => {
						audience = value;
					}
					"status" => {
						status = value;
					}
					"category" => {
						category = value;
					}
					_ => continue,
				}
			}
		}

		let url = if query.is_empty() {
			format!(
				"{WWW_URL}/manhua/list-r-{region}-a-{audience}-s-{status}-c-{category}-page-{page}.html"
			)
		} else {
			format!("{WWW_URL}/search?q={}&p={page}", encode_uri(query.as_str()))
		};
		let class = if query.is_empty() {
			"comic-book"
		} else {
			"comicbook"
		};
		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(items) = html.select(&format!("div[class*='{class}']")) {
			for element in items {
				let href = element
					.select_first("a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let Some(key) = href.split('/').next_back().filter(|s| !s.is_empty()) else {
					continue;
				};
				let cover = element
					.select_first("a>img")
					.and_then(|node| node.attr("data-original"))
					.and_then(handle_cover);
				let title = element
					.select_first("div>h2>a")
					.and_then(|node| node.text())
					.unwrap_or_default();
				entries.push(Manga {
					key: key.to_string(),
					cover,
					title,
					..Default::default()
				});
			}
		}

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
		let url = format!("{WWW_URL}/manhua/{id}");
		let html = Request::get(&url)?.html()?;

		if needs_details {
			manga.cover = html
				.select_first(".comic-cover>img")
				.and_then(|node| node.attr("src"))
				.and_then(handle_cover);
			if let Some(title) = html
				.select_first(".comic-title")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let authors: Vec<String> = html
				.select_first("meta[property='og:novel:author']")
				.and_then(|node| node.attr("content"))
				.map(|text| {
					text.split(' ')
						.map(|part| part.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = html
				.select_first(".comic_story")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select_first("meta[property='og:novel:category']")
				.and_then(|node| node.attr("content"))
				.map(|text| {
					text.split(' ')
						.map(|part| part.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match html
				.select_first("meta[property='og:novel:status']")
				.and_then(|node| node.attr("content"))
				.as_deref()
			{
				Some("连载中") => MangaStatus::Ongoing,
				Some("已完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.content_rating = match html
				.select_first(".comic_age")
				.and_then(|node| node.text())
				.as_deref()
			{
				Some("青年" | "女青") => ContentRating::Suggestive,
				_ => ContentRating::Safe,
			};
			manga.url = Some(url);
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(items) = html.select(".links-of-books>li>a") {
				for (index, element) in items.into_iter().enumerate() {
					let href = element.attr("href").unwrap_or_default();
					let Some(chapter_id) = href
						.split('/')
						.next_back()
						.map(|s| s.replace(".html", ""))
						.filter(|s| !s.is_empty())
					else {
						continue;
					};
					let title = element.text().filter(|s| !s.is_empty());
					chapters.push(Chapter {
						url: Some(format!("{WWW_URL}/manhua/{id}/{chapter_id}.html")),
						key: chapter_id,
						title,
						chapter_number: Some((index + 1) as f32),
						..Default::default()
					});
				}
			}
			chapters.reverse();
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/manhua/{}/{}.html", manga.key, chapter.key);
		let text = Request::get(&url)?.string()?;
		let encoded = text
			.split_once("var img_data = ")
			.and_then(|(_, rest)| rest.split_once(';'))
			.map(|(raw, _)| raw.replace('\'', ""))
			.ok_or_else(|| AidokuError::message("Missing img_data"))?;
		let data = general_purpose::STANDARD
			.decode(encoded.trim())
			.map_err(|_| AidokuError::message("Invalid base64 img_data"))?;
		let parsed: Value = serde_json::from_slice(&data)?;
		let list = parsed
			.as_array()
			.ok_or_else(|| AidokuError::message("img_data is not an array"))?;
		let sub_path = chapter.key.replace('_', "/");
		let mut pages = Vec::new();
		for item in list {
			if let Some(img) = item.get("img").and_then(Value::as_str) {
				pages.push(Page {
					content: PageContent::url(format!("{STATIC_URL}/{sub_path}/{img}")),
					..Default::default()
				});
			}
		}
		Ok(pages)
	}
}

register_source!(ManhuaDb);
