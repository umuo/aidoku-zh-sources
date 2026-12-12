#![no_std]

use aidoku::{
	AidokuError, Chapter, FilterValue, ImageRequestProvider, Manga, MangaPageResult, MangaStatus,
	Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri_component,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const BASE_URL: &str = "https://www.dingmanhua.com";

fn parse_error(msg: &str) -> AidokuError {
	AidokuError::message(msg)
}

fn numeric_id(id: &str) -> Result<&str> {
	if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
		return Err(parse_error("Invalid numeric ID"));
	}
	Ok(id)
}

fn manga_key(id: &str) -> Result<&str> {
	if id.is_empty()
		|| !id
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
	{
		return Err(parse_error("Invalid manga key"));
	}
	Ok(id)
}

fn resolve_manga_id(id: &str) -> Result<String> {
	manga_key(id)?;
	if numeric_id(id).is_ok() {
		return Ok(id.to_string());
	}
	// 少量作品使用拼音别名；从官方章节链接取得接口所需的数字 ID。
	let html = Request::get(format!("{BASE_URL}/comic/{id}.html"))?.html()?;
	let link = html
		.select_first("a[href^='/chapter/']")
		.and_then(|node| node.attr("href"))
		.unwrap_or_default();
	let id = link
		.strip_prefix("/chapter/")
		.and_then(|link| link.split_once('-'))
		.ok_or_else(|| parse_error("Missing chapter link"))?
		.0;
	Ok(numeric_id(id)?.to_string())
}

fn image_url(url: String) -> Result<String> {
	if url.starts_with("//") {
		Ok(format!("https:{url}"))
	} else if url.starts_with('/') && !url.ends_with("loading.svg") {
		Ok(format!("{BASE_URL}{url}"))
	} else if url.starts_with("https://") || url.starts_with("http://") {
		Ok(url)
	} else {
		Err(parse_error("Invalid image URL"))
	}
}

fn assignment<'a>(script: &'a str, name: &str) -> Result<&'a str> {
	let value = script
		.split_once(name)
		.ok_or_else(|| parse_error("Missing script variable"))?
		.1
		.trim_start();
	let value = value
		.strip_prefix('=')
		.ok_or_else(|| parse_error("Missing assignment operator"))?
		.trim_start();
	Ok(value
		.split([';', '\n', '\r'])
		.next()
		.unwrap_or_default()
		.trim())
}

fn quoted(value: &str) -> Result<&str> {
	let quote = value
		.as_bytes()
		.first()
		.ok_or_else(|| parse_error("Empty quoted literal"))?;
	if (*quote != b'"' && *quote != b'\'')
		|| value.len() < 2
		|| value.as_bytes().last() != Some(quote)
	{
		return Err(parse_error("Invalid quoted literal"));
	}
	let inner = &value[1..value.len() - 1];
	if inner.contains(['"', '\'']) {
		return Err(parse_error("Unexpected inner quote"));
	}
	Ok(inner)
}

struct DingManhua;

impl Source for DingManhua {
	fn new() -> Self {
		Self
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		let mut region = String::from("0");
		let mut tag = String::from("0");
		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if value.is_empty() {
					continue;
				}
				match id.as_str() {
					"category" => {
						numeric_id(&value)?;
						region = value;
					}
					"tag" => {
						numeric_id(&value)?;
						tag = value;
					}
					_ => continue,
				}
			}
		}

		let page = page.max(1);
		let keyword = query.unwrap_or_default();
		// 搜索接口只接受关键词；分类和题材用于浏览目录。
		let url = if keyword.trim().is_empty() {
			format!("{BASE_URL}/sort?category={region}&tag={tag}&page={page}")
		} else {
			format!(
				"{BASE_URL}/search?query={}&page={page}",
				encode_uri_component(keyword.trim())
			)
		};

		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(cards) = html.select(".manga-grid .manga-card") {
			for item in cards {
				let link = item
					.select_first("a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let id = link
					.strip_prefix("/comic/")
					.and_then(|link| link.strip_suffix(".html"))
					.ok_or_else(|| parse_error("Invalid comic link"))?;
				let key = manga_key(id)?.to_string();
				let title = item
					.select_first(".manga-title")
					.and_then(|node| node.text())
					.map(|text| text.trim().to_string())
					.unwrap_or_default();
				if title.is_empty() {
					return Err(parse_error("Empty manga title"));
				}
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
				entries.push(Manga {
					url: Some(format!("{BASE_URL}/comic/{key}.html")),
					key,
					title,
					cover: Some(image_url(cover)?),
					..Default::default()
				});
			}
		}

		let next = format!("page={}", page + 1);
		let has_next_page = html
			.select(".pagination a[href]")
			.map(|links| {
				links.into_iter().any(|node| {
					node.attr("href")
						.unwrap_or_default()
						.split('?')
						.nth(1)
						.unwrap_or_default()
						.split('&')
						.any(|parameter| parameter == next)
				})
			})
			.unwrap_or(false);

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
		let key = manga_key(&manga.key)?.to_string();
		if needs_details {
			let url = format!("{BASE_URL}/comic/{key}.html");
			let html = Request::get(&url)?.html()?;
			let title = html
				.select_first("#mangaTitle")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.unwrap_or_default();
			if title.is_empty() {
				return Err(parse_error("Empty detail title"));
			}
			let status = match html
				.select_first(".meta-status > span:last-child")
				.and_then(|node| node.text())
				.as_deref()
				.map(str::trim)
			{
				Some("连载中" | "连载") => MangaStatus::Ongoing,
				Some("已完结" | "完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			let cover = html
				.select_first("#mangaCover")
				.and_then(|node| node.attr("src"))
				.unwrap_or_default();
			let author = html
				.select_first("#mangaAuthor")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|text| !text.is_empty());
			let description = html
				.select_first("#mangaDescription")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|text| !text.is_empty());
			let tags: Vec<String> = html
				.select("#mangaTags .tag")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.map(|text| text.trim().to_string())
						.filter(|text| !text.is_empty())
						.collect()
				})
				.unwrap_or_default();

			manga.url = Some(url);
			manga.title = title;
			manga.cover = Some(image_url(cover)?);
			manga.authors = author.map(|name| vec![name]);
			manga.description = description;
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = status;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			let resolved_id = resolve_manga_id(&key)?;
			// 网页初始目录最多 25 章，必须调用站点加载完整目录的接口。
			let response: Value = Request::post(format!("{BASE_URL}/comic/{resolved_id}"))?
				.header("Content-Type", "application/json")
				.body(b"{}")
				.json_owned()?;
			if response.get("code").and_then(Value::as_i64) != Some(0) {
				return Err(parse_error("Chapter API error"));
			}
			let entries = response
				.get("data")
				.and_then(|d| d.get("chapters"))
				.and_then(Value::as_array)
				.ok_or_else(|| parse_error("Missing chapters array"))?;
			let mut chapters = Vec::new();
			for item in entries {
				let chapter_id = item
					.get("id")
					.and_then(Value::as_i64)
					.ok_or_else(|| parse_error("Invalid chapter id"))?;
				let content_id = item
					.get("contentId")
					.and_then(Value::as_i64)
					.ok_or_else(|| parse_error("Invalid contentId"))?;
				let title = item
					.get("chapterName")
					.and_then(Value::as_str)
					.map(str::trim)
					.unwrap_or_default()
					.to_string();
				if chapter_id <= 0 || content_id.to_string() != resolved_id || title.is_empty() {
					return Err(parse_error("Invalid chapter entry"));
				}
				chapters.push(Chapter {
					key: chapter_id.to_string(),
					title: Some(title),
					url: Some(format!(
						"{BASE_URL}/chapter/{resolved_id}-{chapter_id}.html"
					)),
					language: Some(String::from("zh")),
					..Default::default()
				});
			}
			if chapters.is_empty() {
				return Err(parse_error("Empty chapters"));
			}
			let count = chapters.len();
			for (index, chapter) in chapters.iter_mut().enumerate() {
				// chapterNum 是图片张数，并非章节序号。
				chapter.chapter_number = Some((count - index) as f32);
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let html = Request::get(format!(
			"{BASE_URL}/chapter/{}-{}.html",
			resolve_manga_id(&manga.key)?,
			numeric_id(&chapter.key)?
		))?
		.html()?;
		if let Some(scripts) = html.select("script") {
			for script_node in scripts {
				let script = script_node.data().unwrap_or_default();
				if !script.contains("var num") || !script.contains("var pasd") {
					continue;
				}
				// 只解析站点的数字和 URL 字面量，不执行 eval 或任意脚本。
				let count = assignment(&script, "var num")?;
				let count = count
					.strip_prefix("eval(")
					.and_then(|count| count.strip_suffix(')'))
					.ok_or_else(|| parse_error("Invalid num eval"))?;
				let count = quoted(count.trim())?;
				numeric_id(count)?;
				let count = count
					.parse::<usize>()
					.map_err(|_| parse_error("Invalid page count"))?;
				if count == 0 || count > 2000 {
					return Err(parse_error("Page count out of range"));
				}
				let prefix = quoted(assignment(&script, "var pasd")?)?.replace("\\/", "/");
				let prefix = image_url(prefix)?;
				if !prefix.ends_with('/') || prefix.contains(['\\', '?', '#']) {
					return Err(parse_error("Invalid image prefix"));
				}
				return Ok((0..count)
					.map(|index| Page {
						content: PageContent::url(format!("{prefix}{}.webp", index + 1)),
						..Default::default()
					})
					.collect());
			}
		}
		Err(parse_error("Page script not found"))
	}
}

impl ImageRequestProvider for DingManhua {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", &format!("{BASE_URL}/")))
	}
}

register_source!(DingManhua, ImageRequestProvider);
