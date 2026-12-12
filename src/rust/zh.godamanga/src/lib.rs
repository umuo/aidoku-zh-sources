#![no_std]
extern crate alloc;

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, ImageRequestProvider, Listing,
	ListingProvider, Manga, MangaPageResult, MangaStatus, Page, PageContent, PageContext, Result,
	Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

// 与已验证的同上游图源复用相同解码实现；该文件须随完整仓库一起检出。
#[path = "../../zh.baozimh2/src/decoder.rs"]
mod decoder;

const WWW_URL: &str = "https://godamh.com";
const API_URL: &str = "https://v2.apikk.top";

fn parse_error(msg: &str) -> AidokuError {
	AidokuError::message(msg)
}

fn manga_mid(id: &str) -> Result<String> {
	if let Some((_, mid)) = id.split_once('/') {
		if !mid.is_empty() && mid.bytes().all(|byte| byte.is_ascii_digit()) {
			return Ok(mid.to_string());
		}
	}
	// 兼容尚未刷新详情、只保存了站点 slug 的旧书架条目。
	let slug = id
		.split('/')
		.next()
		.ok_or_else(|| parse_error("Invalid slug"))?;
	let html = Request::get(format!("{WWW_URL}/manga/{slug}"))?.html()?;
	let mid = html
		.select_first("#mangachapters")
		.and_then(|node| node.attr("data-mid"))
		.unwrap_or_default();
	if mid.is_empty() || !mid.bytes().all(|byte| byte.is_ascii_digit()) {
		return Err(parse_error("Missing data-mid"));
	}
	Ok(mid)
}

fn handle_cover_url(url: String) -> String {
	if let Some((_, tail)) = url.rsplit_once("url=") {
		tail.replace("%3A", ":")
			.replace("%2F", "/")
			.replace("&w=250&q=60", "")
	} else {
		url
	}
}

fn parse_card_list(html: &aidoku::imports::html::Document) -> Vec<Manga> {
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
				.map(handle_cover_url)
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

struct GodaManga;

impl Source for GodaManga {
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
			} else if category.len() <= 2 {
				format!("manga-genre/{category}")
			} else {
				format!("manga-tag/{category}")
			};
			format!("{WWW_URL}/{category_str}/page/{page}")
		} else {
			format!("{WWW_URL}/s/{}?page={page}", encode_uri(query.as_str()))
		};
		let html = Request::get(&url)?.html()?;
		let entries = parse_card_list(&html);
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
		let slug = manga.key.split('/').next().unwrap_or_default().to_string();
		if needs_details {
			let url = format!("{WWW_URL}/manga/{slug}");
			let html = Request::get(&url)?.html()?;
			let mid = html
				.select_first("#mangachapters")
				.and_then(|node| node.attr("data-mid"))
				.unwrap_or_default();
			if !mid.is_empty() {
				manga.key = format!("{slug}/{mid}");
			}
			manga.cover = html
				.select_first("meta[property='og:image']")
				.and_then(|node| node.attr("content"))
				.map(handle_cover_url)
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first("title")
				.and_then(|node| node.text())
				.map(|t| t.replace("-G站漫畫", ""))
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
						.map(|text| text.replace(',', "").trim().to_string())
						.filter(|text| !text.is_empty())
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
						.map(|text| {
							text.replace(',', "")
								.replace("热门漫画", "")
								.replace('#', "")
								.replace("热门推荐", "")
								.trim()
								.to_string()
						})
						.filter(|text| !text.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.url = Some(url);
			manga.status = MangaStatus::Ongoing;
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			let mid = manga_mid(&manga.key)?;
			let url = format!("{API_URL}/api/v2/manga/get?mid={mid}&mode=all");
			let json: Value = Request::get(&url)?
				.header("Origin", WWW_URL)
				.header("Referer", WWW_URL)
				.json_owned()?;
			let list = json
				.get("data")
				.and_then(|d| d.get("chapters"))
				.and_then(Value::as_array)
				.ok_or_else(|| parse_error("Missing chapters array"))?;
			let mut chapters = Vec::new();
			for (index, item) in list.iter().enumerate() {
				let Some(attributes) = item.get("attributes").and_then(Value::as_object) else {
					continue;
				};
				let Some(id) = item.get("id").and_then(Value::as_i64) else {
					continue;
				};
				let title = attributes
					.get("title")
					.and_then(Value::as_str)
					.map(ToString::to_string);
				let ch_slug = attributes
					.get("slug")
					.and_then(Value::as_str)
					.unwrap_or_default();
				chapters.push(Chapter {
					key: id.to_string(),
					title,
					chapter_number: Some((index + 1) as f32),
					url: Some(format!("{WWW_URL}/manga/{slug}/{ch_slug}")),
					..Default::default()
				});
			}
			chapters.reverse();
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!(
			"{API_URL}/api/v2/chapter/getinfo?m={}&c={}",
			manga_mid(&manga.key)?,
			chapter.key
		);
		let json: Value = Request::get(&url)?
			.header("Origin", WWW_URL)
			.header("Referer", WWW_URL)
			.json_owned()?;
		let images = json
			.get("data")
			.and_then(|d| d.get("info"))
			.and_then(|i| i.get("images"))
			.and_then(Value::as_object)
			.ok_or_else(|| parse_error("Missing images object"))?;
		let line = images.get("line").and_then(Value::as_i64).unwrap_or(1);
		let image_data = images
			.get("images")
			.ok_or_else(|| parse_error("Missing images field"))?;
		let decoded_value: Value;
		let list = if let Some(encoded) = image_data.as_str() {
			let decoded = decoder::decode_images(encoded)
				.map_err(|_| parse_error("Failed decoding images"))?;
			decoded_value = serde_json::from_str(&decoded)?;
			decoded_value
				.as_array()
				.ok_or_else(|| parse_error("Decoded images is not an array"))?
		} else {
			image_data
				.as_array()
				.ok_or_else(|| parse_error("Images field is not an array"))?
		};

		let mut pages = Vec::new();
		for item in list {
			let path = item
				.get("url")
				.and_then(Value::as_str)
				.ok_or_else(|| parse_error("Missing image url"))?;
			if path.trim().is_empty() {
				return Err(parse_error("Empty image path"));
			}
			pages.push(Page {
				content: PageContent::url(decoder::image_url(path, line)),
				..Default::default()
			});
		}
		if pages.is_empty() {
			return Err(parse_error("Empty page list"));
		}
		Ok(pages)
	}
}

impl ListingProvider for GodaManga {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let list = match listing.name.as_str() {
			"人气推荐" => "hots",
			"热门更新" => "dayup",
			"最新上架" => "newss",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/{list}/page/{page}");
		let html = Request::get(&url)?.html()?;
		let entries = parse_card_list(&html);
		Ok(MangaPageResult {
			entries,
			has_next_page: true,
		})
	}
}

impl ImageRequestProvider for GodaManga {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(GodaManga, ListingProvider, ImageRequestProvider);
