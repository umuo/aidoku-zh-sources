#![no_std]

use aidoku::{
	AidokuError, Chapter, FilterValue, ImageRequestProvider, Manga, MangaPageResult, MangaStatus,
	Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri_component,
	imports::net::Request,
	prelude::*,
};

const BASE_URL: &str = "https://www.guazimanhua.com";

fn parse_error(message: &str) -> AidokuError {
	AidokuError::message(message)
}

fn numeric_id(id: &str) -> Result<&str> {
	if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
		return Err(parse_error("Invalid numeric ID"));
	}
	Ok(id)
}

fn link_id(link: &str) -> Result<String> {
	let id = link
		.split_once("?id=")
		.ok_or_else(|| parse_error("Missing ID in link"))?
		.1;
	Ok(numeric_id(id.split('&').next().unwrap_or_default())?.to_string())
}

fn image_url(url: String) -> Result<String> {
	if url.starts_with("//") {
		Ok(format!("https:{url}"))
	} else if url.starts_with('/') {
		Ok(format!("{BASE_URL}{url}"))
	} else if url.starts_with("https://") || url.starts_with("http://") {
		Ok(url)
	} else {
		Err(parse_error("Invalid image URL"))
	}
}

struct GuaziManhua;

impl Source for GuaziManhua {
	fn new() -> Self {
		Self
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		let page = page.max(1);
		let mut url = format!("{BASE_URL}/category.php?page={page}");
		if let Some(keyword) = query {
			let keyword = keyword.trim();
			if !keyword.is_empty() {
				url.push_str(&format!("&keyword={}", encode_uri_component(keyword)));
			}
		}
		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if !value.is_empty() && matches!(id.as_str(), "cid" | "city" | "is_end" | "sort") {
					url.push_str(&format!("&{id}={value}"));
				}
			}
		}

		let html = Request::get(&url)?.html()?;
		let mut entries = Vec::new();
		if let Some(cards) = html.select(".grid > .card") {
			for item in cards {
				let link = item
					.select_first("h3 a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let key = link_id(&link)?;
				let title = item
					.select_first("h3 a")
					.and_then(|node| node.text())
					.map(|text| text.trim().to_string())
					.unwrap_or_default();
				if title.is_empty() {
					return Err(parse_error("Empty manga title"));
				}
				let cover = item
					.select_first("img.cover")
					.and_then(|node| node.attr("src"))
					.unwrap_or_default();
				entries.push(Manga {
					url: Some(format!("{BASE_URL}/comic.php?id={key}")),
					key,
					title,
					cover: Some(image_url(cover)?),
					..Default::default()
				});
			}
		}

		let next = format!("page={}", page + 1);
		let has_next_page = html
			.select(".pagination a, nav.pager a")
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
		let id = numeric_id(&manga.key)?;
		let url = format!("{BASE_URL}/comic.php?id={id}");
		let html = Request::get(&url)?.html()?;

		if needs_details {
			let title = html
				.select_first("#cinema-title")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.unwrap_or_default();
			if title.is_empty() {
				return Err(parse_error("Empty manga detail title"));
			}
			let status = match html
				.select_first(".cinema-info .meta span.badge")
				.and_then(|node| node.text())
				.as_deref()
				.map(str::trim)
			{
				Some("连载") => MangaStatus::Ongoing,
				Some("完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			let cover = html
				.select_first("img.cinema-cover")
				.and_then(|node| node.attr("src"))
				.unwrap_or_default();
			let author = html
				.select_first(".cinema-strip a[href^='/author.php']")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|text| !text.is_empty());
			let description = html
				.select_first(".cinema-info > p")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|text| !text.is_empty());
			let tags: Vec<String> = html
				.select(".cinema-info .meta a.badge")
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
			let mut chapters = Vec::new();
			// 仅取完整的桌面目录，避免重复收录移动端和“最新章节”入口；网页按新到旧排列。
			if let Some(items) = html.select("[data-chapter-list] a") {
				for item in items {
					let href = item.attr("href").unwrap_or_default();
					let key = link_id(&href)?;
					let title = item
						.text()
						.map(|text| text.trim().to_string())
						.filter(|text| !text.is_empty());
					chapters.push(Chapter {
						url: Some(format!("{BASE_URL}/chapter.php?id={key}")),
						key,
						title,
						language: Some(String::from("zh")),
						..Default::default()
					});
				}
			}
			if chapters.is_empty() {
				return Err(parse_error("Empty chapter list"));
			}
			let count = chapters.len();
			for (index, chapter) in chapters.iter_mut().enumerate() {
				chapter.chapter_number = Some((count - index) as f32);
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, _manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let id = numeric_id(&chapter.key)?;
		let url = format!("{BASE_URL}/chapter.php?id={id}");
		let html = Request::get(&url)?.html()?;
		let stream_images: Vec<String> = html
			.select(".comic-page-stream img.reading-image")
			.map(|list| {
				list.into_iter()
					.filter_map(|node| node.attr("src"))
					.collect()
			})
			.unwrap_or_default();
		let raw_images = if stream_images.is_empty() {
			html.select(".reader-images img.reading-image")
				.map(|list| {
					list.into_iter()
						.filter_map(|node| node.attr("src"))
						.collect()
				})
				.unwrap_or_default()
		} else {
			stream_images
		};
		let mut pages = Vec::new();
		for src in raw_images {
			pages.push(Page {
				content: PageContent::url(image_url(src)?),
				..Default::default()
			});
		}
		if pages.is_empty() {
			return Err(parse_error("Empty page list"));
		}
		Ok(pages)
	}
}

impl ImageRequestProvider for GuaziManhua {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", &format!("{BASE_URL}/")))
	}
}

register_source!(GuaziManhua, ImageRequestProvider);
