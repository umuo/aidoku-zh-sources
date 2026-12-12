#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, ImageRequestProvider, Listing,
	ListingProvider, Manga, MangaPageResult, MangaStatus, Page, PageContent, PageContext, Result,
	Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};

const WWW_URL: &str = "https://bakamh.com";

fn parse_grid(html: &aidoku::imports::html::Document) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(".page-item-detail") {
		for item in items {
			let href = item
				.select_first(".item-thumb>a")
				.and_then(|node| node.attr("href"))
				.unwrap_or_default();
			let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back() else {
				continue;
			};
			let cover = item
				.select_first(".item-thumb>a>img")
				.and_then(|node| node.attr("src"))
				.map(|s| s.replace("-175x238", ""))
				.filter(|s| !s.is_empty());
			let title = item
				.select_first(".item-summary>.post-title>h3>a")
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
	entries
}

struct BakaMh;

impl Source for BakaMh {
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
		let mut finish = String::new();
		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if id == "finish" {
					finish = value;
				}
			}
		}

		let url = if query.is_empty() {
			let path = if finish.is_empty() {
				String::new()
			} else {
				format!("{finish}/")
			};
			format!("{WWW_URL}/{path}page/{page}/")
		} else {
			format!(
				"{WWW_URL}/page/{page}/?s={}&post_type=wp-manga",
				encode_uri(query.as_str())
			)
		};
		let html = Request::get(&url)?.html()?;
		let entries = if query.is_empty() {
			parse_grid(&html)
		} else {
			let mut list = Vec::new();
			if let Some(items) = html.select(".c-tabs-item__content") {
				for item in items {
					let href = item
						.select_first(".col-4>.tab-thumb>a")
						.and_then(|node| node.attr("href"))
						.unwrap_or_default();
					let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back()
					else {
						continue;
					};
					let cover = item
						.select_first(".col-4>.tab-thumb>a>img")
						.and_then(|node| node.attr("src"))
						.map(|s| s.replace("-193x278", ""))
						.filter(|s| !s.is_empty());
					let title = item
						.select_first(".col-8>.tab-summary>.post-title>h3>a")
						.and_then(|node| node.text())
						.unwrap_or_default();
					list.push(Manga {
						key: key.to_string(),
						cover,
						title,
						..Default::default()
					});
				}
			}
			list
		};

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
		let url = format!("{WWW_URL}/manga/{}/", manga.key);
		let html = Request::get(&url)?.html()?;

		if needs_details {
			manga.cover = html
				.select_first("meta[property='og:image']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first("meta[property='og:title']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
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
			manga.authors = (!authors.is_empty()).then_some(authors);
			let len = html
				.select(".post-content>div")
				.map(|l| l.size())
				.unwrap_or(0);
			if len > 0 {
				manga.description = html
					.select_first(&format!(".post-content>div:nth-child({len})>div>p"))
					.and_then(|node| node.text())
					.filter(|s| !s.is_empty());
			}
			let tags: Vec<String> = html
				.select(".tags-content>a")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = if len > 2 {
				match html
					.select_first(&format!(
						".post-content>div:nth-child({})>.summary-content",
						len - 2
					))
					.and_then(|node| node.text())
					.as_deref()
					.map(str::trim)
				{
					Some("OnGoing") => MangaStatus::Ongoing,
					Some("Completed") => MangaStatus::Completed,
					_ => MangaStatus::Unknown,
				}
			} else {
				MangaStatus::Unknown
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			// 站点已将章节节点改为 mkjp-chapter，保留旧类名兼容历史页面。
			let list = html
				.select(".wp-manga-chapter>a, .mkjp-chapter>a")
				.ok_or_else(|| AidokuError::message("Empty chapter list"))?;
			let len = list.size();
			if len == 0 {
				return Err(AidokuError::message("Empty chapter list"));
			}
			let mut chapters = Vec::new();
			for (index, item) in list.into_iter().enumerate() {
				let ch_url = item.attr("href").unwrap_or_default();
				let Some(key) = ch_url
					.split('/')
					.filter(|part| !part.is_empty())
					.next_back()
				else {
					continue;
				};
				let title = item
					.text()
					.map(|t| t.trim().to_string())
					.filter(|s| !s.is_empty());
				chapters.push(Chapter {
					key: key.to_string(),
					title,
					chapter_number: Some((len - index) as f32),
					url: Some(ch_url),
					..Default::default()
				});
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/manga/{}/{}", manga.key, chapter.key);
		let html = Request::get(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select("img[id]") {
			for item in items {
				if let Some(src) = item.attr("src") {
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

impl ListingProvider for BakaMh {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let name = match listing.name.as_str() {
			"新作" => "newmanga",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/{name}/page/{page}/");
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_grid(&html),
			has_next_page: true,
		})
	}
}

impl ImageRequestProvider for BakaMh {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(BakaMh, ListingProvider, ImageRequestProvider);
