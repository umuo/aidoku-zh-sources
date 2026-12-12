#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, Manga, MangaPageResult, MangaStatus, Page, PageContent,
	Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::{defaults::defaults_get, net::Request},
	prelude::*,
};

const DEFAULT_URL: &str = "https://www.mxs13.cc";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

fn get_url() -> String {
	let url = defaults_get::<String>("url").unwrap_or_default();
	if url.trim().is_empty() {
		String::from(DEFAULT_URL)
	} else {
		url.trim_end_matches('/').to_string()
	}
}

fn gen_request(url: &str) -> Result<Request> {
	Ok(Request::get(url)?.header("User-Agent", UA))
}

struct Mxshm;

impl Source for Mxshm {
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
		let mut tag = String::from("全部");
		let mut area = String::from("-1");
		let mut end = String::from("-1");

		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				if value.is_empty() {
					continue;
				}
				match id.as_str() {
					"tag" => {
						tag = value;
					}
					"area" => {
						area = value;
					}
					"end" => {
						end = value;
					}
					_ => continue,
				}
			}
		}

		let base_url = get_url();
		let url = if query.is_empty() {
			format!(
				"{base_url}/booklist?tag={}&area={area}&end={end}&page={page}",
				encode_uri(tag.as_str())
			)
		} else {
			format!("{base_url}/search?keyword={}", encode_uri(query.as_str()))
		};
		let html = gen_request(&url)?.html()?;
		let has_next_page = query.is_empty();
		let mut entries = Vec::new();
		if let Some(items) = html.select(".mh-item") {
			for item in items {
				let href = item
					.select_first("a")
					.and_then(|node| node.attr("href"))
					.unwrap_or_default();
				let Some(key) = href.split('/').next_back().filter(|s| !s.is_empty()) else {
					continue;
				};
				let cover = item
					.select_first("a>p")
					.and_then(|node| node.attr("style"))
					.map(|style| style.replace("background-image: url(", "").replace(')', ""))
					.filter(|s| !s.is_empty());
				let title = item
					.select_first(".mh-item-detali>h2>a")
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
		let base_url = get_url();
		let url = format!("{base_url}/book/{}", manga.key);
		let html = gen_request(&url)?.html()?;

		if needs_details {
			let mut cover = html
				.select_first(".banner_detail_form>.cover>img")
				.and_then(|node| node.attr("src"))
				.unwrap_or_default();
			if cover.is_empty() {
				cover = html
					.select_first(".detail-main-cover>img")
					.and_then(|node| node.attr("data-original"))
					.unwrap_or_default();
			}
			if let Some(title) = html
				.select_first(".banner_detail_form>.info>h1, .detail-main-info-title")
				.and_then(|node| node.text())
				.map(|t| t.trim().to_string())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let mut authors: Vec<String> = html
				.select_first(".banner_detail_form>.info>p:nth-child(3)")
				.and_then(|node| node.text())
				.map(|text| {
					text.trim()
						.replace("作者：", "")
						.split('&')
						.map(|part| part.trim().to_string())
						.filter(|part| !part.is_empty())
						.collect()
				})
				.unwrap_or_default();
			if authors.is_empty() {
				if let Some(items) = html.select(".detail-main-info-author") {
					for item in items {
						let text = item.text().unwrap_or_default();
						if let Some(name) = text.trim().strip_prefix("作者：") {
							authors = name
								.split('&')
								.map(|part| part.trim().to_string())
								.filter(|part| !part.is_empty())
								.collect();
							break;
						}
					}
				}
			}
			manga.cover = (!cover.is_empty()).then_some(cover);
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = html
				.select_first(".banner_detail_form>.info>.content, .detail-desc")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(
					".banner_detail_form>.info>p:nth-child(5)>span>a, .detail-main-info-class a",
				)
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.map(|text| text.trim().to_string())
						.filter(|text| !text.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match html
				.select_first(".banner_detail_form>.info>p:nth-child(4)>span:nth-child(1)>span")
				.and_then(|node| node.text())
				.as_deref()
				.map(str::trim)
			{
				Some("连载中") => MangaStatus::Ongoing,
				Some("已完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::Webtoon;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(items) = html.select("#detail-list-select>li>a") {
				for (index, item) in items.into_iter().enumerate() {
					let href = item.attr("href").unwrap_or_default();
					let Some(key) = href.split('/').next_back().filter(|s| !s.is_empty()) else {
						continue;
					};
					let key = key.to_string();
					let title = item
						.text()
						.map(|t| t.trim().to_string())
						.filter(|s| !s.is_empty());
					chapters.push(Chapter {
						url: Some(format!("{base_url}/chapter/{key}")),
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
		let url = format!("{}/chapter/{}", get_url(), chapter.key);
		let html = gen_request(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select(".comicpage>div>img,#cp_img>img") {
			for item in items {
				if let Some(src) = item.attr("data-original") {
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

register_source!(Mxshm);
