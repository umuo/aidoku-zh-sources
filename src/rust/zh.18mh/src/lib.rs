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

const WWW_URL: &str = "https://18mh.org";
const FILTER_GENRE: [&str; 4] = ["hanman", "zhenrenxiezhen", "riman", "aixiezhen"];

fn parse_cards(html: &aidoku::imports::html::Document) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(".pb-2>a") {
		for item in items {
			let href = item.attr("href").unwrap_or_default();
			let Some(key) = href.split('/').next_back().filter(|s| !s.is_empty()) else {
				continue;
			};
			let cover = item
				.select_first("div>img")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty());
			let title = item
				.select_first("div>h3")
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

struct Mh18;

impl Source for Mh18 {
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
		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if id == "category" {
					category = value;
				}
			}
		}

		let url = if query.is_empty() {
			let category_str = if category.is_empty() {
				String::from("manga")
			} else if FILTER_GENRE.contains(&category.as_str()) {
				format!("manga-genre/{category}")
			} else {
				format!("manga-tag/{category}")
			};
			format!("{WWW_URL}/{category_str}/page/{page}")
		} else {
			format!("{WWW_URL}/s/{}?page={page}", encode_uri(query.as_str()))
		};
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_cards(&html),
			has_next_page: true,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		let slug = manga.key.split('/').next().unwrap_or_default().to_string();
		let mut mid = manga
			.key
			.split_once('/')
			.map(|(_, m)| m.to_string())
			.unwrap_or_default();

		if needs_details || mid.is_empty() {
			let url = format!("{WWW_URL}/manga/{slug}");
			let html = Request::get(&url)?.html()?;
			let parsed_mid = html
				.select_first("#mangachapters")
				.and_then(|node| node.attr("data-mid"))
				.unwrap_or_default();
			if !parsed_mid.is_empty() {
				mid = parsed_mid;
				manga.key = format!("{slug}/{mid}");
			}
			if needs_details {
				manga.cover = html
					.select_first("meta[property='og:image']")
					.and_then(|node| node.attr("content"))
					.filter(|s| !s.is_empty());
				if let Some(title) = html
					.select_first("title")
					.and_then(|node| node.text())
					.map(|t| t.replace("-18漫畫", ""))
					.filter(|s| !s.is_empty())
				{
					manga.title = title;
				}
				let authors: Vec<String> = html
					.select("a[href*=author]>span")
					.map(|items| {
						items
							.into_iter()
							.filter_map(|node| node.text())
							.map(|t| t.replace(',', "").trim().to_string())
							.filter(|s| !s.is_empty())
							.collect()
					})
					.unwrap_or_default();
				manga.authors = (!authors.is_empty()).then_some(authors);
				manga.description = html
					.select_first(".text-medium.my-unit-md")
					.and_then(|node| node.text())
					.filter(|s| !s.is_empty());
				let tags: Vec<String> = html
					.select(".py-1>a:not([href*=author])>span")
					.map(|items| {
						items
							.into_iter()
							.filter_map(|node| node.text())
							.map(|t| {
								t.replace(',', "")
									.replace("熱門漫畫", "")
									.replace('#', "")
									.replace("推荐", "")
									.trim()
									.to_string()
							})
							.filter(|s| !s.is_empty())
							.collect()
					})
					.unwrap_or_default();
				manga.tags = (!tags.is_empty()).then_some(tags);
				manga.status = match html
					.select_first("h1.mb-2>span")
					.and_then(|node| node.text())
					.as_deref()
					.map(str::trim)
				{
					Some("連載中") => MangaStatus::Ongoing,
					Some("完結") => MangaStatus::Completed,
					_ => MangaStatus::Unknown,
				};
				manga.url = Some(url);
				manga.content_rating = ContentRating::NSFW;
				manga.viewer = Viewer::Webtoon;
			}
		}

		if needs_chapters {
			if mid.is_empty() {
				return Err(AidokuError::message("Missing mid"));
			}
			let url = format!("{WWW_URL}/manga/get?mid={mid}&mode=all");
			let html = Request::get(&url)?.html()?;
			let mut chapters = Vec::new();
			if let Some(items) = html.select("#allchapterlist>.chapteritem>a") {
				for (index, item) in items.into_iter().enumerate() {
					let key = item.attr("data-cs").unwrap_or_default();
					if key.is_empty() {
						continue;
					}
					let title = item
						.select_first("div>span:nth-child(1)")
						.and_then(|node| node.text())
						.map(|t| t.trim().to_string())
						.filter(|s| !s.is_empty());
					let ch_slug = item.attr("href").unwrap_or_default();
					chapters.push(Chapter {
						key,
						title,
						chapter_number: Some((index + 1) as f32),
						url: Some(format!("{WWW_URL}/{ch_slug}")),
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
		let mid = manga
			.key
			.split_once('/')
			.map(|(_, m)| m)
			.filter(|m| !m.is_empty())
			.ok_or_else(|| AidokuError::message("Missing mid"))?;
		let url = format!("{WWW_URL}/chapter/getcontent?m={mid}&c={}", chapter.key);
		let html = Request::get(&url)?.header("Referer", WWW_URL).html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select("#chapcontent>div>img") {
			for item in items {
				let src = item
					.attr("data-src")
					.filter(|s| !s.is_empty())
					.or_else(|| item.attr("src"))
					.unwrap_or_default();
				if !src.is_empty() {
					pages.push(Page {
						content: PageContent::url(src),
						..Default::default()
					});
				}
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for Mh18 {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let list = match listing.name.as_str() {
			"人气推荐" => "hots",
			"热门更新" => "dayup",
			"最新上架" => "newss",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/{list}/page/{page}");
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_cards(&html),
			has_next_page: true,
		})
	}
}

impl ImageRequestProvider for Mh18 {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(Mh18, ListingProvider, ImageRequestProvider);
