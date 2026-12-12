#![no_std]

use aidoku::{
	AidokuError, Chapter, ContentRating, FilterValue, Listing, ListingProvider, Manga,
	MangaPageResult, MangaStatus, Page, PageContent, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use serde_json::Value;

const WWW_URL: &str = "https://m.zaimanhua.com";
const API_URL: &str = "https://manhua.zaimanhua.com/api/v1";
const APP_URL: &str = "https://manhua.zaimanhua.com/app/v1";
const V4_APP_URL: &str = "https://v4api.zaimanhua.com/app/v1";

struct ZaiManhua;

impl Source for ZaiManhua {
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
		let mut status = String::from("0");
		let mut audience = String::from("0");
		let mut theme = String::from("0");
		let mut cate = String::from("0");
		let mut first_letter = String::new();
		let sort_type = "0";

		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				match id.as_str() {
					"status" => {
						status = value;
					}
					"audience" => {
						audience = value;
					}
					"theme" => {
						theme = value;
					}
					"cate" => {
						cate = value;
					}
					"firstLetter" => {
						first_letter = value;
					}
					_ => continue,
				}
			}
		}

		let url = if query.is_empty() {
			format!(
				"{API_URL}/comic1/filter?sortType={sort_type}&page={page}&size=18&status={status}&audience={audience}&theme={theme}&cate={cate}&firstLetter={first_letter}"
			)
		} else {
			format!(
				"{APP_URL}/search/index?keyword={}&source=0&page={page}&size=20",
				encode_uri(query.as_str())
			)
		};

		let json: Value = Request::get(&url)?.json_owned()?;
		let data = json
			.get("data")
			.and_then(Value::as_object)
			.ok_or_else(|| AidokuError::message("Missing data object"))?;

		let mut entries = Vec::new();
		if query.is_empty() {
			if let Some(list) = data.get("comicList").and_then(Value::as_array) {
				for item in list {
					let Some(id) = item.get("id").and_then(Value::as_i64) else {
						continue;
					};
					let cover = item
						.get("cover")
						.and_then(Value::as_str)
						.filter(|s| !s.is_empty())
						.map(ToString::to_string);
					let title = item
						.get("name")
						.and_then(Value::as_str)
						.unwrap_or_default()
						.to_string();
					entries.push(Manga {
						key: id.to_string(),
						cover,
						title,
						..Default::default()
					});
				}
			}
		} else if let Some(list) = data.get("list").and_then(Value::as_array) {
			for item in list {
				let Some(id) = item.get("id").and_then(Value::as_i64) else {
					continue;
				};
				let cover = item
					.get("cover")
					.and_then(Value::as_str)
					.filter(|s| !s.is_empty())
					.map(ToString::to_string);
				let title = item
					.get("title")
					.and_then(Value::as_str)
					.unwrap_or_default()
					.to_string();
				entries.push(Manga {
					key: id.to_string(),
					cover,
					title,
					..Default::default()
				});
			}
		}

		let has_next_page = !entries.is_empty();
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
		let id = manga.key.clone();
		let url = format!("{V4_APP_URL}/comic/detail/{id}");
		let json: Value = Request::get(&url)?.json_owned()?;
		let data = json
			.get("data")
			.and_then(|d| d.get("data"))
			.and_then(Value::as_object)
			.ok_or_else(|| AidokuError::message("Missing comic detail data"))?;

		if needs_details {
			manga.cover = data
				.get("cover")
				.and_then(Value::as_str)
				.filter(|s| !s.is_empty())
				.map(ToString::to_string);
			if let Some(title) = data.get("title").and_then(Value::as_str) {
				manga.title = title.to_string();
			}
			let authors: Vec<String> = data
				.get("authors")
				.and_then(Value::as_array)
				.map(|list| {
					list.iter()
						.filter_map(|item| item.get("tag_name").and_then(Value::as_str))
						.map(ToString::to_string)
						.collect()
				})
				.unwrap_or_default();
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = data
				.get("description")
				.and_then(Value::as_str)
				.filter(|s| !s.is_empty())
				.map(ToString::to_string);
			manga.url = Some(format!("{WWW_URL}/pages/comic/detail?id={id}"));
			let tags: Vec<String> = data
				.get("types")
				.and_then(Value::as_array)
				.map(|list| {
					list.iter()
						.filter_map(|item| item.get("tag_name").and_then(Value::as_str))
						.map(ToString::to_string)
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = match data
				.get("status")
				.and_then(Value::as_array)
				.and_then(|arr| arr.first())
				.and_then(|item| item.get("tag_name"))
				.and_then(Value::as_str)
			{
				Some("连载中") => MangaStatus::Ongoing,
				Some("已完结") => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let mut chapters = Vec::new();
			if let Some(list) = data
				.get("chapters")
				.and_then(Value::as_array)
				.and_then(|groups| groups.first())
				.and_then(|group| group.get("data"))
				.and_then(Value::as_array)
			{
				let len = list.len();
				for (index, item) in list.iter().enumerate() {
					let Some(chapter_id) = item.get("chapter_id").and_then(Value::as_i64) else {
						continue;
					};
					let chapter_key = chapter_id.to_string();
					let title = item
						.get("chapter_title")
						.and_then(Value::as_str)
						.map(ToString::to_string);
					chapters.push(Chapter {
						key: chapter_key.clone(),
						title,
						chapter_number: Some((len - index) as f32),
						url: Some(format!(
							"{WWW_URL}/pages/comic/page?comic_id={id}&chapter_id={chapter_key}"
						)),
						..Default::default()
					});
				}
			}
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!(
			"{API_URL}/comic1/chapter/detail?channel=pc&app_name=zmh&version=1.0.0&comic_id={}&chapter_id={}",
			manga.key, chapter.key
		);
		let json: Value = Request::get(&url)?.json_owned()?;
		let list = json
			.get("data")
			.and_then(|d| d.get("chapterInfo"))
			.and_then(|c| c.get("page_url"))
			.and_then(Value::as_array)
			.ok_or_else(|| AidokuError::message("Missing page_url"))?;
		let mut pages = Vec::new();
		for item in list {
			if let Some(url) = item.as_str() {
				pages.push(Page {
					content: PageContent::url(url),
					..Default::default()
				});
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for ZaiManhua {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let (cate, duration) = match listing.name.as_str() {
			"周人气排行" => ("1", "1"),
			"月人气排行" => ("1", "2"),
			"总人气排行" => ("1", "3"),
			"周点击排行" => ("2", "1"),
			"月点击排行" => ("2", "2"),
			"总点击排行" => ("2", "3"),
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};

		let url = format!(
			"{API_URL}/comic1/rank_list?channel=pc&app_name=zmh&version=1.0.0&page={page}&size=10&duration={duration}&cate={cate}&tag=0&theme=0"
		);
		let json: Value = Request::get(&url)?.json_owned()?;
		let list = json
			.get("data")
			.and_then(|d| d.get("list"))
			.and_then(Value::as_array)
			.ok_or_else(|| AidokuError::message("Missing rank list"))?;
		let mut entries = Vec::new();
		for item in list {
			let Some(id) = item.get("comic_id").and_then(Value::as_i64) else {
				continue;
			};
			let cover = item
				.get("cover")
				.and_then(Value::as_str)
				.filter(|s| !s.is_empty())
				.map(ToString::to_string);
			let title = item
				.get("title")
				.and_then(Value::as_str)
				.unwrap_or_default()
				.to_string();
			entries.push(Manga {
				key: id.to_string(),
				cover,
				title,
				..Default::default()
			});
		}

		let has_next_page = !entries.is_empty();
		Ok(MangaPageResult {
			entries,
			has_next_page,
		})
	}
}

register_source!(ZaiManhua, ListingProvider);
