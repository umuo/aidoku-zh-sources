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

mod helper;

const FILTER_ODFIE: [&str; 2] = ["addtime", "edittime"];

fn parse_error(msg: &str) -> AidokuError {
	AidokuError::message(msg)
}

fn substring_after<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
	text.split_once(needle).map(|(_, after)| after)
}

fn substring_before<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
	text.split_once(needle).map(|(before, _)| before)
}

struct ZeroBywns;

impl Source for ZeroBywns {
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
		let mut category_id = String::new();
		let mut jindu = String::new();
		let mut shuxing = String::new();
		let mut area = String::new();
		let mut odfie = String::from("addtime");
		let mut order = String::from("desc");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => match id.as_str() {
					"category_id" => {
						category_id = value;
					}
					"jindu" => {
						jindu = value;
					}
					"shuxing" => {
						shuxing = value;
					}
					"area" => {
						area = value;
					}
					_ => continue,
				},
				FilterValue::Sort {
					index, ascending, ..
				} => {
					if let Some(field) = FILTER_ODFIE.get(index as usize) {
						odfie = (*field).to_string();
					}
					if ascending {
						order = String::from("asc");
					}
				}
				_ => continue,
			}
		}

		let mut entries = Vec::new();
		if query.is_empty() {
			let mut url = format!(
				"{}/plugin.php?id=jameson_manhua&c=index&a=ku",
				helper::get_url()
			);
			if !category_id.is_empty() {
				url.push_str(&format!("&category_id={category_id}"));
			}
			if !jindu.is_empty() {
				url.push_str(&format!("&jindu={jindu}"));
			}
			if !shuxing.is_empty() {
				url.push_str(&format!("&shuxing={}", encode_uri(shuxing.as_str())));
			}
			if !area.is_empty() {
				url.push_str(&format!("&area={}", encode_uri(area.as_str())));
			}
			url.push_str(&format!("&odfie={odfie}&order={order}&page={page}"));

			let html = helper::get_html(url)?;
			if let Some(items) = html.select(".uk-card, .col-50:has(a[href*='kuid='])") {
				for item in items {
					let href = item
						.select_first("div:nth-child(1)>a, a[href*='kuid=']")
						.and_then(|node| node.attr("href"))
						.unwrap_or_default();
					let Some(key) = href.split('=').next_back().filter(|s| !s.is_empty()) else {
						continue;
					};
					let cover = item
						.select_first("img")
						.and_then(|node| node.attr("src"))
						.filter(|s| !s.is_empty());
					let title = item
						.select_first("div:nth-child(2)>p>a, .image-title")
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
		} else {
			let url = format!(
				"{}/plugin.php?id=jameson_manhua&c=index&a=search&keyword={}&page={page}",
				helper::get_url(),
				encode_uri(query.as_str())
			);
			let html = helper::get_html(url)?;
			if let Some(items) = html.select(".uk-card") {
				for item in items {
					let href = item.attr("href").unwrap_or_default();
					let Some(key) = href.split('=').next_back().filter(|s| !s.is_empty()) else {
						continue;
					};
					let cover = item
						.select_first("div:nth-child(1)>img")
						.and_then(|node| node.attr("src"))
						.filter(|s| !s.is_empty());
					let title = item
						.select_first("div:nth-child(2)>p")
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
		let url = format!(
			"{}/plugin.php?id=jameson_manhua&c=index&a=bofang&kuid={id}",
			helper::get_url()
		);
		let html = helper::get_html(url.clone())?;

		if needs_details {
			manga.cover = html
				.select_first(".uk-width-medium>img, .col-33>img")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first(".uk-margin-left>ul>li>h3, .col-66 h3")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let authors: Vec<String> = html
				.select_first(
					".uk-margin-left>ul>li>.cl>a[href*='zuozhe'], .shuxinglabel>span:first-child",
				)
				.and_then(|node| node.text())
				.map(|text| {
					text.replace("作者:", "")
						.split('×')
						.map(|part| part.trim().to_string())
						.filter(|part| !part.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = html
				.select_first(".uk-margin-left>ul>li>.uk-alert, .summary")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(
					".uk-margin-left>ul>li>.cl>a[href*='category'], .shuxinglabel>a[href*='category']",
				)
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
				.select_first(
					".uk-margin-left>ul>li>.cl>span:nth-child(6), .shuxinglabel>span:last-of-type",
				)
				.and_then(|node| node.text())
				.as_deref()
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
			let mut chapters = Vec::new();
			if let Some(list) = html.select(".muludiv>a, .zjlist a[href*='zjid=']") {
				for (index, item) in list.into_iter().enumerate() {
					let href = item.attr("href").unwrap_or_default();
					let Some(key) = href.split('=').next_back().filter(|s| !s.is_empty()) else {
						continue;
					};
					let key = key.to_string();
					let title = item.text().filter(|s| !s.is_empty());
					chapters.push(Chapter {
						url: Some(format!(
							"{}/plugin.php?id=jameson_manhua&a=read&zjid={key}",
							helper::get_url()
						)),
						key,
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

	fn get_page_list(&self, _manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!(
			"{}/plugin.php?id=jameson_manhua&a=read&zjid={}",
			helper::get_url(),
			chapter.key
		);
		let html = helper::get_html(url)?;
		let text = html
			.select_first("html")
			.and_then(|node| node.html())
			.unwrap_or_default();
		let mut urls = Vec::new();
		if let Some(rest) = substring_after(&text, "let listimg=") {
			let list = substring_before(rest, ";")
				.ok_or_else(|| parse_error("Missing listimg terminator"))?;
			let parsed: Value = serde_json::from_str(list)?;
			let arr = parsed
				.as_array()
				.ok_or_else(|| parse_error("listimg is not an array"))?;
			for item in arr {
				let file = item
					.get("file")
					.and_then(Value::as_str)
					.ok_or_else(|| parse_error("Missing file URL"))?;
				urls.push(file.to_string());
			}
		} else {
			// 仅解析页面中的 JSON 字符串字面量，不执行站点 JavaScript。
			let marker = if text.contains("window.imagelist.push(") {
				"window.imagelist.push("
			} else {
				"zjinfoimages.push("
			};
			for rest in text.split(marker).skip(1) {
				let literal = substring_before(rest, ");")
					.ok_or_else(|| parse_error("Missing push terminator"))?;
				let value: String = serde_json::from_str(literal.trim())?;
				urls.push(value);
			}
		}
		if urls.is_empty() {
			return Err(parse_error("Empty page URLs"));
		}
		let mut pages = Vec::new();
		for page_url in urls {
			if !page_url.starts_with("http://") && !page_url.starts_with("https://") {
				return Err(parse_error("Invalid page URL"));
			}
			pages.push(Page {
				content: PageContent::url(page_url),
				..Default::default()
			});
		}
		Ok(pages)
	}
}

impl ImageRequestProvider for ZeroBywns {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(helper::apply_image_headers(Request::get(url)?))
	}
}

register_source!(ZeroBywns, ImageRequestProvider);
