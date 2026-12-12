#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, Manga, MangaPageResult, MangaStatus, Page,
	PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const WWW_URL: &str = "https://www.baozimh.com";
const IMG_URL: &str = "https://static-tw.baozimh.com";

struct Baozimh1;

impl Source for Baozimh1 {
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
		let mut category = String::from("all");
		let mut region = String::from("all");
		let mut status = String::from("all");

		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if value.is_empty() {
					continue;
				}
				match id.as_str() {
					"category" => {
						category = value;
					}
					"region" => {
						region = value;
					}
					"status" => {
						status = value;
					}
					_ => continue,
				}
			}
		}

		let has_next_page = query.is_empty();
		let mut entries = Vec::new();
		if query.is_empty() {
			let url = format!(
				"{WWW_URL}/api/bzmhq/amp_comic_list?type={category}&region={region}&state={status}&page={page}&language=tw"
			);
			let json: Value = Request::get(&url)?.json_owned()?;
			let list = json
				.get("items")
				.and_then(Value::as_array)
				.ok_or_else(|| AidokuError::message("Missing items array"))?;
			for item in list {
				let Some(key) = item.get("comic_id").and_then(Value::as_str) else {
					continue;
				};
				let cover = item
					.get("topic_img")
					.and_then(Value::as_str)
					.filter(|s| !s.is_empty())
					.map(|img| format!("{IMG_URL}/cover/{img}?w=285&h=375&q=100"));
				let title = item
					.get("name")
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
		} else {
			let url = format!("{WWW_URL}/search/?q={}", encode_uri(query.as_str()));
			let html = Request::get(&url)?.html()?;
			if let Some(list) = html.select(".pure-g>.comics-card") {
				for item in list {
					let href = item
						.select_first(".comics-card__info")
						.and_then(|node| node.attr("href"))
						.unwrap_or_default();
					let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back()
					else {
						continue;
					};
					let cover = item
						.select_first(".comics-card__poster>amp-img")
						.and_then(|node| node.attr("src"))
						.filter(|s| !s.is_empty());
					let title = item
						.select_first(".comics-card__title")
						.and_then(|node| node.text())
						.map(|text| text.trim().to_string())
						.unwrap_or_default();
					entries.push(Manga {
						key: key.to_string(),
						cover,
						title,
						..Default::default()
					});
				}
			}
		}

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
		let orig_id = manga.key.clone();
		let url = format!("{WWW_URL}/comic/{orig_id}");
		let html = Request::get(&url)?.html()?;

		if needs_details {
			if let Some(read_url) = html
				.select_first("meta[name='og:novel:read_url']")
				.and_then(|node| node.attr("content"))
			{
				if let Some(resolved_id) = read_url
					.split('/')
					.filter(|part| !part.is_empty())
					.next_back()
				{
					manga.key = resolved_id.to_string();
				}
			}
			manga.cover = html
				.select_first("meta[name='og:image']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first("meta[name='og:novel:book_name']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			manga.authors = html
				.select_first("meta[name='og:novel:author']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty())
				.map(|author| vec![author]);
			manga.description = html
				.select_first("meta[name='og:description']")
				.and_then(|node| node.attr("content"))
				.map(|desc| desc.split(',').skip(2).collect::<Vec<&str>>().join(", "))
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select_first("meta[name='og:novel:category']")
				.and_then(|node| node.attr("content"))
				.map(|raw| {
					raw.split(',')
						.map(str::trim)
						.filter(|tag| !tag.is_empty() && !tag.starts_with("types"))
						.map(ToString::to_string)
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match html
				.select_first("meta[name='og:novel:status']")
				.and_then(|node| node.attr("content"))
				.as_deref()
			{
				Some("連載中") => MangaStatus::Ongoing,
				Some("已完結") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let comic_key = manga.key.clone();
			let mut chapters = Vec::new();
			if let Some(list) = html.select("div[id^='chapter']>div>a") {
				for (index, item) in list.into_iter().enumerate() {
					let href = item.attr("href").unwrap_or_default();
					let chapter_id: String = href
						.split('&')
						.skip(1)
						.filter_map(|part| part.split('=').nth(1))
						.collect::<Vec<&str>>()
						.join("_");
					if chapter_id.is_empty() {
						continue;
					}
					let title = item
						.select_first("div>span")
						.and_then(|node| node.text())
						.filter(|s| !s.is_empty());
					chapters.push(Chapter {
						url: Some(format!(
							"{WWW_URL}/comic/chapter/{comic_key}/{chapter_id}.html"
						)),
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
		let mut pages = Vec::new();
		let mut current_chapter_id = chapter.key;

		loop {
			let url = format!(
				"{WWW_URL}/comic/chapter/{}/{current_chapter_id}.html",
				manga.key
			);
			let html = Request::get(&url)?.html()?;
			let next_chapter_id = html
				.select_first("#next-chapter")
				.and_then(|node| node.attr("href"))
				.and_then(|href| {
					href.split('/')
						.next_back()
						.map(|part| part.replace(".html", ""))
				})
				.unwrap_or_default();

			if let Some(list) = html.select("amp-img[id^='chapter-img']") {
				for item in list {
					if let Some(src) = item.attr("src") {
						let page_url = src.replace("fcomic", "scomic");
						pages.push(Page {
							content: PageContent::url(page_url),
							..Default::default()
						});
					}
				}
			}

			let prefix_parts: Vec<&str> = current_chapter_id.split('_').collect();
			if prefix_parts.len() < 2 {
				break;
			}
			let prefix = format!("{}_{}", prefix_parts[0], prefix_parts[1]);
			if !next_chapter_id.starts_with(&prefix) || next_chapter_id == current_chapter_id {
				break;
			}
			current_chapter_id = next_chapter_id;
		}

		Ok(pages)
	}
}

register_source!(Baozimh1);
