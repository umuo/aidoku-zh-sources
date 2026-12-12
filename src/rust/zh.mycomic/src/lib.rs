#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, ImageRequestProvider, Manga, MangaPageResult, MangaStatus,
	Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use regex::Regex;
use serde_json::Value;

const WWW_URL: &str = "https://mycomic.com/cn";
const FILTER_SORT: [&str; 3] = ["", "update", "views"];

fn extract_chapter_number(title: &str) -> Option<f32> {
	let re =
		Regex::new(r"(?:第\s*)(\d+(?:\.\d+)?)|(\d+(?:\.\d+)?)\s*(?:话|話|章|回|卷|册|冊)").ok()?;
	if let Some(captures) = re.captures(title) {
		if let Some(num_match) = captures.get(1).or_else(|| captures.get(2)) {
			if let Ok(num) = num_match.as_str().parse::<f32>() {
				return Some(num);
			}
		}
	}
	None
}

struct MyComic;

impl Source for MyComic {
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
		let mut tag = String::new();
		let mut country = String::new();
		let mut audience = String::new();
		let mut year = String::new();
		let mut end = String::new();
		let mut sort = String::new();

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"tag" => {
						tag = value;
					}
					"country" => {
						country = value;
					}
					"audience" => {
						audience = value;
					}
					"year" => {
						year = value;
					}
					"end" => {
						end = value;
					}
					_ => continue,
				},
				FilterValue::Sort {
					index, ascending, ..
				} => {
					if let Some(s) = FILTER_SORT.get(index as usize) {
						sort = (*s).to_string();
						if sort.is_empty() && ascending {
							sort.push_str("time");
						} else if !sort.is_empty() && !ascending {
							sort = format!("-{sort}");
						}
					}
				}
				_ => continue,
			}
		}

		let url = if query.is_empty() {
			format!(
				"{WWW_URL}/comics?filter[tag]={tag}&filter[country]={country}&filter[audience]={audience}&filter[year]={year}&filter[end]={end}&sort={sort}&page={page}"
			)
		} else {
			format!(
				"{WWW_URL}/comics?q={}&page={page}",
				encode_uri(query.as_str())
			)
		};
		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(items) = html.select(".group") {
			for item in items {
				let href = item
					.select_first("a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let Some(key) = href.split('/').filter(|part| !part.is_empty()).next_back() else {
					continue;
				};
				let img = item.select_first("a>img");
				let cover = img
					.as_ref()
					.and_then(|node| node.attr("data-src"))
					.filter(|s| !s.is_empty())
					.or_else(|| {
						img.as_ref()
							.and_then(|node| node.attr("src"))
							.filter(|s| !s.is_empty())
					});
				let title = img
					.as_ref()
					.and_then(|node| node.attr("alt"))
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
		let url = format!("{WWW_URL}/comics/{}", manga.key);
		let html = Request::get(&url)?.html()?;

		if needs_details {
			let cdn_url = html
				.select_first("body[x-data]")
				.and_then(|node| node.attr("x-data"))
				.unwrap_or_default();
			let cdn_base = if let Some(start) = cdn_url.find("cdnUrl: '") {
				if let Some(end) = cdn_url[start + 9..].find('\'') {
					format!("https://{}", &cdn_url[start + 9..start + 9 + end])
				} else {
					String::from("https://biccam.com")
				}
			} else {
				String::from("https://biccam.com")
			};

			let mut cover = html
				.select_first("meta[name='og:image']")
				.and_then(|node| node.attr("content"))
				.unwrap_or_default();
			if cover.is_empty() {
				cover = html
					.select_first("img.object-cover")
					.and_then(|node| node.attr("src"))
					.unwrap_or_default();
			}
			if !cover.is_empty() && !cover.starts_with("http") {
				if cover.starts_with("//") {
					cover = format!("https:{cover}");
				} else if cover.starts_with('/') {
					cover = format!("{cdn_base}{cover}");
				}
			}
			if let Some(title) = html
				.select_first("title")
				.and_then(|node| node.text())
				.map(|t| t.replace(" - MYCOMIC - 我的漫画", ""))
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			manga.cover = (!cover.is_empty()).then_some(cover);
			manga.authors = html
				.select_first("meta[name='author']")
				.and_then(|node| node.attr("content"))
				.filter(|s| !s.is_empty())
				.map(|author| vec![author]);
			let mut description = html
				.select_first("div[x-show='show']")
				.and_then(|node| node.text())
				.map(|t| t.trim().to_string())
				.unwrap_or_default();
			if description.is_empty() {
				description = html
					.select_first("meta[name='description']")
					.and_then(|node| node.attr("content"))
					.map(|t| t.trim().to_string())
					.unwrap_or_default();
			}
			manga.description = (!description.is_empty()).then_some(description);
			let tags: Vec<String> = html
				.select("a[href*='tag']")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match html
				.select_first("div[data-flux-badge]")
				.and_then(|node| node.text())
				.as_deref()
				.map(str::trim)
			{
				Some("连载中") => MangaStatus::Ongoing,
				Some("已完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let mut all_chapters = Vec::new();
			if let Some(elements) = html.select("div[x-data*='chapters']") {
				for element in elements {
					let scanlator = element
						.select_first("div[data-flux-subheading] div")
						.and_then(|node| node.text())
						.map(|t| t.trim().to_string())
						.filter(|s| !s.is_empty());
					let data = element.attr("x-data").unwrap_or_default();
					let Some(after) = data.split_once("chapters:").map(|(_, r)| r) else {
						continue;
					};
					let Some(before) = after.split_once("],").map(|(l, _)| l) else {
						continue;
					};
					let json_text = format!("{}]", before.trim());
					let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&json_text) else {
						continue;
					};
					let len = list.len();
					for (index, item) in list.iter().enumerate() {
						let Some(ch_id) = item.get("id").and_then(Value::as_i64) else {
							continue;
						};
						let title = item
							.get("title")
							.and_then(Value::as_str)
							.unwrap_or_default()
							.to_string();
						let chapter_num = (len - index) as f32;
						let chapter_or_volume =
							extract_chapter_number(&title).unwrap_or(chapter_num);
						let (ch, vo) = if title.trim().ends_with('卷') {
							(None, Some(chapter_or_volume))
						} else {
							(Some(chapter_or_volume), None)
						};
						let chapter_key = ch_id.to_string();
						all_chapters.push(Chapter {
							url: Some(format!("{WWW_URL}/chapters/{chapter_key}")),
							key: chapter_key,
							title: (!title.is_empty()).then_some(title),
							volume_number: vo,
							chapter_number: ch,
							scanlators: scanlator.clone().map(|s| vec![s]),
							..Default::default()
						});
					}
				}
			}
			manga.chapters = Some(all_chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, _manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/chapters/{}", chapter.key);
		let html = Request::get(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select("img.page") {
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

impl ImageRequestProvider for MyComic {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(MyComic, ImageRequestProvider);
