#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, Listing, ListingProvider, Manga, MangaPageResult,
	MangaStatus, Page, PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};

const WWW_URL: &str = "https://hanime1.me";

fn parse_cards(html: &aidoku::imports::html::Document) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(".comic-rows-videos-div>a") {
		for item in items {
			let href = item.attr("href").unwrap_or_default();
			let Some(key) = href.split('/').next_back().filter(|s| !s.is_empty()) else {
				continue;
			};
			let cover = item
				.select_first("img")
				.and_then(|node| node.attr("data-srcset"))
				.filter(|s| !s.is_empty());
			let title = item
				.select_first("div>.comic-rows-videos-title")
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

struct Hanime1;

impl Source for Hanime1 {
	fn new() -> Self {
		Self
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		_filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		let query = query.unwrap_or_default();
		let url = format!(
			"{WWW_URL}/comics/search?query={}&page={page}",
			encode_uri(query.as_str())
		);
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
		let id = manga.key.clone();
		if needs_details {
			let url = format!("{WWW_URL}/comic/{id}");
			let html = Request::get(&url)?.html()?;
			manga.cover = html
				.select_first("meta[property='og:image']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty());
			let title = html
				.select("h3[class^=title]>span")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.map(|t| t.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect::<Vec<String>>()
						.join(" ")
				})
				.unwrap_or_default();
			if !title.is_empty() {
				manga.title = title;
			}
			manga.authors = html
				.select_first("a[href*=artists]>div[style]")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
				.map(|author| vec![author]);
			manga.description = html
				.select_first("meta[property='og:description']")
				.and_then(|node| node.attr("content"))
				.map(|t| t.trim().to_string())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select("a[href*=tags]>div[style]")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.map(|t| t.trim().to_string())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.url = Some(url);
			manga.status = MangaStatus::Unknown;
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			manga.chapters = Some(vec![Chapter {
				url: Some(format!("{WWW_URL}/comic/{id}/1")),
				key: id,
				title: Some(String::from("第 1 话")),
				chapter_number: Some(1.0),
				..Default::default()
			}]);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, _chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/comic/{}", manga.key);
		let html = Request::get(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select(".comics-panel-margin>a>img") {
			for item in items {
				if let Some(src) = item.attr("data-srcset") {
					let page_url = src.replace("//t", "//i").replace("t.", ".");
					if !page_url.is_empty() {
						pages.push(Page {
							content: PageContent::url(page_url),
							..Default::default()
						});
					}
				}
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for Hanime1 {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let sort = match listing.name.as_str() {
			"日榜" => "popular-today",
			"周榜" => "popular-week",
			"总榜" => "popular",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/comics/search?sort={sort}&query=&page={page}");
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_cards(&html),
			has_next_page: true,
		})
	}
}

register_source!(Hanime1, ListingProvider);
