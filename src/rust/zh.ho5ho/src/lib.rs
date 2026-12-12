#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, ImageRequestProvider, Manga, MangaPageResult,
	MangaStatus, Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const WWW_URL: &str = "https://www.ho5ho.com";
const MANGA_URL: &str = "https://www.ho5ho.com/%E4%B8%AD%E5%AD%97h%E6%BC%AB";
const FILTER_SORT: [&str; 3] = ["latest", "rating", "views"];

struct Ho5ho;

impl Source for Ho5ho {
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
		let mut sort = String::from("latest");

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
				_ => continue,
			}
		}

		let url = if query.is_empty() {
			if category.is_empty() {
				format!("{WWW_URL}/page/{page}/?m_orderby={sort}")
			} else {
				format!(
					"{WWW_URL}/manga-genre/{}/page/{page}/?m_orderby={sort}",
					encode_uri(category.as_str())
				)
			}
		} else {
			format!(
				"{WWW_URL}/page/{page}/?s={}&post_type=wp-manga",
				encode_uri(query.as_str())
			)
		};

		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(items) = html.select("div[class*='c-image-hover']>a, .ho5ho-v2-card-cover") {
			for item in items {
				let href = item.attr("href").unwrap_or_default();
				let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back() else {
					continue;
				};
				let image = item.select_first("img");
				let mut cover = image
					.as_ref()
					.and_then(|node| node.attr("data-src"))
					.unwrap_or_default();
				if cover.is_empty() {
					cover = image
						.as_ref()
						.and_then(|node| node.attr("src"))
						.unwrap_or_default();
				}
				let mut title = item.attr("title").unwrap_or_default();
				if title.is_empty() {
					title = item.attr("aria-label").unwrap_or_default();
				}
				entries.push(Manga {
					key: key.to_string(),
					cover: (!cover.is_empty()).then(|| encode_uri(cover.as_str())),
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
		let url = format!("{MANGA_URL}/{id}/");
		let html = Request::get(&url)?.html()?;

		if needs_details {
			let mut cover = html
				.select_first(".summary_image>a>img")
				.and_then(|node| node.attr("data-src"))
				.map(|s| s.replace("193x278", "175x238"))
				.unwrap_or_default();
			if cover.is_empty() {
				cover = html
					.select_first("meta[property='og:image']")
					.and_then(|node| node.attr("content"))
					.unwrap_or_default();
			}
			let mut title = html
				.select_first(".post-title>h1")
				.and_then(|node| node.text())
				.unwrap_or_default();
			if title.is_empty() {
				title = html
					.select_first("meta[property='og:title']")
					.and_then(|node| node.attr("content"))
					.unwrap_or_default();
			}
			let authors: Vec<String> = html
				.select(".author-content>a")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			let description = html
				.select(".description-summary>div>p, .ho5ho-v3-story p")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.collect::<Vec<String>>()
						.join("\n")
				})
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(".genres-content>a")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			let status = match html
				.select_first(".post-status>div:nth-child(2)>.summary-content")
				.and_then(|node| node.text())
				.as_deref()
				.map(str::trim)
			{
				Some("OnGoing") => MangaStatus::Ongoing,
				Some("Completed") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};

			manga.cover = (!cover.is_empty()).then(|| encode_uri(cover.as_str()));
			if !title.is_empty() {
				manga.title = title;
			}
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = description;
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.url = Some(url);
			manga.status = status;
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(items) = html.select(".wp-manga-chapter>a") {
				for (index, item) in items.into_iter().enumerate() {
					let ch_url = item.attr("href").unwrap_or_default();
					let Some(key) = ch_url
						.split('/')
						.filter(|part| !part.is_empty())
						.next_back()
					else {
						continue;
					};
					let title = item.text().filter(|s| !s.is_empty());
					chapters.push(Chapter {
						key: key.to_string(),
						title,
						chapter_number: Some((index + 1) as f32),
						url: Some(ch_url),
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
		let url = format!("{MANGA_URL}/{}/{}/", manga.key, chapter.key);
		let text = Request::get(&url)?.string()?;
		let list_json = text
			.split_once("var chapter_preloaded_images = ")
			.and_then(|(_, rest)| rest.split_once(", chapter_images_per_page ="))
			.map(|(json, _)| json)
			.ok_or_else(|| AidokuError::message("Missing chapter_preloaded_images"))?;
		let parsed: Value = serde_json::from_str(list_json)?;
		let list = parsed
			.as_array()
			.ok_or_else(|| AidokuError::message("Images JSON is not an array"))?;
		let mut pages = Vec::new();
		for item in list {
			if let Some(page_url) = item.as_str() {
				pages.push(Page {
					content: PageContent::url(page_url),
					..Default::default()
				});
			}
		}
		Ok(pages)
	}
}

impl ImageRequestProvider for Ho5ho {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(Ho5ho, ImageRequestProvider);
