#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, Listing, ListingProvider, Manga,
	MangaPageResult, MangaStatus, Page, PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const WWW_URL: &str = "https://www.gufengmh.com";
const IMG_URL: &str = "https://res1.xiaoqinre.com";
const FILTER_SORT: [&str; 3] = ["post", "update", "click"];

fn parse_list(html: &aidoku::imports::html::Document, selector: &str) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(selector) {
		for item in items {
			let href = item
				.select_first(".cover")
				.and_then(|node| node.attr("href"))
				.unwrap_or_default();
			let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back() else {
				continue;
			};
			let cover = item
				.select_first(".cover>img")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty());
			let title = item
				.select_first(".ell>a")
				.and_then(|node| node.text())
				.map(|t| t.trim().to_string())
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

struct GufengMh;

impl Source for GufengMh {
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
		let mut genre = String::new();
		let mut region = String::new();
		let mut status = String::new();
		let mut sort = String::from("click");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"genre" => {
						genre = value;
					}
					"region" => {
						region = value;
					}
					"status" => {
						status = value;
					}
					_ => continue,
				},
				FilterValue::Sort {
					index, ascending, ..
				} => {
					if let Some(s) = FILTER_SORT.get(index as usize) {
						sort = if ascending {
							format!("-{s}")
						} else {
							(*s).to_string()
						};
					}
				}
				_ => continue,
			}
		}

		let url = if query.is_empty() {
			format!("{WWW_URL}/list/{genre}-{region}-{status}/{sort}/{page}/")
		} else {
			format!(
				"{WWW_URL}/search/?keywords={}&page={page}",
				encode_uri(query.as_str())
			)
		};
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_list(&html, ".book-list>li"),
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
		let url = format!("{WWW_URL}/manhua/{id}/");
		let html = Request::get(&url)?.html()?;

		if needs_details {
			manga.cover = html
				.select_first(".book-cover>.cover>img")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first(".book-title>h1>span")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			manga.authors = html
				.select_first("a[href*='author']")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
				.map(|author| vec![author]);
			manga.description = html
				.select_first("#intro-cut>p")
				.and_then(|node| node.text())
				.map(|t| {
					t.replace("漫画简介：", "")
						.replace("介绍:", "")
						.trim()
						.to_string()
				})
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(".detail-list>li:nth-child(2)>span:nth-child(1)>a")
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
			manga.status = match html
				.select_first(".detail-list>li:nth-child(1)>span:nth-child(1)>a")
				.and_then(|node| node.text())
				.as_deref()
			{
				Some("已完结") => MangaStatus::Completed,
				Some("连载中") => MangaStatus::Ongoing,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(items) = html.select("#chapter-list-1>li>a") {
				for (index, item) in items.into_iter().enumerate() {
					let href = item.attr("href").unwrap_or_default();
					let Some(chapter_id) = href
						.split('/')
						.next_back()
						.map(|s| s.replace(".html", ""))
						.filter(|s| !s.is_empty())
					else {
						continue;
					};
					let title = item
						.select_first("span")
						.and_then(|node| node.text())
						.filter(|s| !s.is_empty());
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
		let list_json = text
			.split_once("var chapterImages = ")
			.and_then(|(_, rest)| rest.split_once(';'))
			.map(|(json, _)| json)
			.ok_or_else(|| AidokuError::message("Missing chapterImages"))?;
		let path = text
			.split_once("var chapterPath = ")
			.and_then(|(_, rest)| rest.split_once(';'))
			.map(|(p, _)| p.replace('"', ""))
			.unwrap_or_default();
		let parsed: Value = serde_json::from_str(list_json)?;
		let list = parsed
			.as_array()
			.ok_or_else(|| AidokuError::message("chapterImages is not an array"))?;
		let mut pages = Vec::new();
		for item in list {
			if let Some(file) = item.as_str() {
				pages.push(Page {
					content: PageContent::url(format!("{IMG_URL}/{path}{file}")),
					..Default::default()
				});
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for GufengMh {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let name = match listing.name.as_str() {
			"总人气榜" => "popularity",
			"日人气榜" => "popularity-daily",
			"周人气榜" => "popularity-weekly",
			"月人气榜" => "popularity-monthly",
			"总点击榜" => "click",
			"日点击榜" => "click-daily",
			"周点击榜" => "click-weekly",
			"月点击榜" => "click-monthly",
			"总订阅榜" => "subscribe",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/rank/{name}/");
		let html = Request::get(&url)?.html()?;
		Ok(MangaPageResult {
			entries: parse_list(&html, ".rank-list>li"),
			has_next_page: false,
		})
	}
}

register_source!(GufengMh, ListingProvider);
