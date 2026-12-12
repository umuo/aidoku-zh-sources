#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, ImageRequestProvider, Manga, MangaPageResult, MangaStatus,
	Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};

const WWW_URL: &str = "https://yandanshe.com";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const FILTER_SORT: [&str; 2] = ["time", "like"];

struct YanDanShe;

impl Source for YanDanShe {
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
		let mut tag = String::new();
		let mut sort = String::from("time");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"category" => {
						category = value;
					}
					"status" => {
						status = value;
					}
					"tag" => {
						tag = value;
					}
					_ => continue,
				},
				FilterValue::Sort { index, .. } => {
					if let Some(s) = FILTER_SORT.get(index as usize) {
						sort = (*s).to_string();
					}
				}
				_ => continue,
			}
		}

		if category.is_empty() || status.is_empty() {
			category.clear();
			status.clear();
		}

		let url = if query.is_empty() {
			format!(
				"{WWW_URL}/{category}{status}/page/{page}/?tag={}&sort={sort}",
				encode_uri(tag.as_str())
			)
		} else {
			format!("{WWW_URL}/page/{page}/?s={}", encode_uri(query.as_str()))
		};
		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(items) = html.select("article") {
			for item in items {
				let href = item
					.select_first("h3>a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back() else {
					continue;
				};
				let cover = item
					.select_first(".thumbnail>a>img")
					.and_then(|node| node.attr("src"))
					.filter(|s| !s.is_empty());
				let title = item
					.select_first("h3>a")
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
		let url = format!("{WWW_URL}/{}", manga.key);
		let html = Request::get(&url)?.html()?;

		if needs_details {
			if let Some(title) = html
				.select_first("h1.article-title")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let authors: Vec<String> = html
				.select(".article-meta>.item-author")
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
				.select_first(".article-content>blockquote>p:nth-child(2)")
				.and_then(|node| node.text())
				.map(|t| t.replace("內容簡介：", ""))
				.filter(|s| !s.is_empty());
			let mut categories: Vec<String> = html
				.select_first(".article-meta>.item-cat>a")
				.and_then(|node| node.text())
				.map(|text| {
					text.trim()
						.split('·')
						.map(|part| part.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			let status = match categories.pop().as_deref() {
				Some("連載") => MangaStatus::Ongoing,
				Some("完結") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			if let Some(tag_nodes) = html.select(".article-tags>.inner>a") {
				for node in tag_nodes {
					if let Some(tag) = node.text().filter(|s| !s.is_empty()) {
						categories.push(tag);
					}
				}
			}
			manga.tags = (!categories.is_empty()).then_some(categories);
			manga.url = Some(url.clone());
			manga.status = status;
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(list) = html.select(".list>*") {
				for (index, item) in list.into_iter().enumerate() {
					let ch_id = item
						.text()
						.map(|t| t.trim().to_string())
						.unwrap_or_default();
					if ch_id.is_empty() {
						continue;
					}
					chapters.push(Chapter {
						title: Some(format!("第 {ch_id} 话")),
						url: Some(format!("{url}/{ch_id}/")),
						key: ch_id,
						chapter_number: Some((index + 1) as f32),
						..Default::default()
					});
				}
			}
			if chapters.is_empty() {
				chapters.push(Chapter {
					key: String::from("1"),
					title: Some(String::from("第 1 话")),
					chapter_number: Some(1.0),
					url: Some(format!("{url}/1/")),
					..Default::default()
				});
			} else {
				chapters.reverse();
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/{}/{}/", manga.key, chapter.key);
		let html = Request::get(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select(".article-content>p>img") {
			for item in items {
				if let Some(src) = item.attr("data-src") {
					let url = src.trim().to_string();
					if !url.is_empty() {
						pages.push(Page {
							content: PageContent::url(url),
							..Default::default()
						});
					}
				}
			}
		}
		Ok(pages)
	}
}

impl ImageRequestProvider for YanDanShe {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?
			.header("Referer", WWW_URL)
			.header("User-Agent", UA))
	}
}

register_source!(YanDanShe, ImageRequestProvider);
