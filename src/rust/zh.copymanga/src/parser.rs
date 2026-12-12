use core::str::FromStr;

use aidoku::{
	Chapter, ContentRating, Manga, MangaStatus, Page, PageContent, Viewer,
	alloc::{String, Vec, format, string::ToString},
};
use serde_json::Value;
use uuid::Uuid;

use crate::helper;

pub fn has_more(data: &Value) -> bool {
	let total = data.get("total").and_then(Value::as_i64).unwrap_or(0);
	let limit = data.get("limit").and_then(Value::as_i64).unwrap_or(0);
	let offset = data.get("offset").and_then(Value::as_i64).unwrap_or(0);
	total > limit + offset
}

pub fn parse_manga_list(manga_list: &[Value]) -> Vec<Manga> {
	manga_list.iter().filter_map(parse_manga).collect()
}

pub fn parse_manga(manga: &Value) -> Option<Manga> {
	let manga = manga
		.get("comic")
		.filter(|v| v.is_object())
		.unwrap_or(manga);
	let id = manga.get("path_word").and_then(Value::as_str)?.to_string();
	let cover = manga
		.get("cover")
		.and_then(Value::as_str)
		.map(str::to_string)
		.filter(|s| !s.is_empty());
	let title = manga
		.get("name")
		.and_then(Value::as_str)
		.unwrap_or_default()
		.to_string();
	let authors: Vec<String> = manga
		.get("author")
		.and_then(Value::as_array)
		.map(|arr| {
			arr.iter()
				.filter_map(|author| author.get("name").and_then(Value::as_str))
				.map(str::to_string)
				.collect()
		})
		.unwrap_or_default();
	let description = manga
		.get("brief")
		.and_then(Value::as_str)
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let url = helper::gen_manga_url(&id);
	let tags: Vec<String> = manga
		.get("theme")
		.and_then(Value::as_array)
		.map(|arr| {
			arr.iter()
				.filter_map(|theme| theme.get("name").and_then(Value::as_str))
				.map(str::to_string)
				.collect()
		})
		.unwrap_or_default();
	let status = match manga
		.get("status")
		.and_then(|v| v.get("value"))
		.and_then(Value::as_i64)
		.unwrap_or(-1)
	{
		0 => MangaStatus::Ongoing,
		1 => MangaStatus::Completed,
		_ => MangaStatus::Unknown,
	};
	let content_rating = match manga
		.get("restrict")
		.and_then(|v| v.get("value"))
		.and_then(Value::as_i64)
		.unwrap_or(-1)
	{
		0 => ContentRating::Safe,
		1 => ContentRating::Suggestive,
		2..=4 => ContentRating::NSFW,
		_ => ContentRating::Safe,
	};

	Some(Manga {
		key: id,
		title,
		cover,
		authors: (!authors.is_empty()).then_some(authors),
		description,
		url: Some(url),
		tags: (!tags.is_empty()).then_some(tags),
		status,
		content_rating,
		viewer: Viewer::RightToLeft,
		..Default::default()
	})
}

pub fn parse_chapter_group(
	manga_id: &str,
	group: Option<&Value>,
	name: &str,
	start: usize,
) -> Vec<Chapter> {
	let Some(list) = group
		.and_then(|g| g.get("chapters"))
		.and_then(Value::as_array)
	else {
		return Vec::new();
	};
	let mut chapters: Vec<Chapter> = Vec::new();

	for (index, item) in list.iter().enumerate() {
		let Some(id) = item.get("id").and_then(Value::as_str).map(str::to_string) else {
			continue;
		};
		let raw_name = item.get("name").and_then(Value::as_str).unwrap_or_default();
		let title = format!("{} - {}", name, raw_name);
		let chapter_number = (index + start + 1) as f32;
		let date_uploaded = Uuid::from_str(&id)
			.ok()
			.and_then(|uuid| uuid.get_timestamp())
			.map(|ts| ts.to_unix().0 as i64);
		let url = helper::gen_chapter_url(manga_id, &id);
		chapters.push(Chapter {
			key: id,
			title: Some(title),
			chapter_number: Some(chapter_number),
			date_uploaded,
			url: Some(url),
			..Default::default()
		});
	}

	chapters
}

pub fn parse_chapter_list(manga: &Value) -> Vec<Chapter> {
	let Some(manga_id) = manga
		.get("build")
		.and_then(|v| v.get("path_word"))
		.and_then(Value::as_str)
	else {
		return Vec::new();
	};
	let Some(groups) = manga.get("groups") else {
		return Vec::new();
	};

	let default = parse_chapter_group(manga_id, groups.get("default"), "默认", 0);
	let tankobon = parse_chapter_group(manga_id, groups.get("tankobon"), "单行本", default.len());
	let other_honyakuchimu = parse_chapter_group(
		manga_id,
		groups.get("other_honyakuchimu"),
		"其它汉化版",
		default.len() + tankobon.len(),
	);
	let karapeji = parse_chapter_group(
		manga_id,
		groups.get("karapeji"),
		"全彩版",
		default.len() + tankobon.len() + other_honyakuchimu.len(),
	);
	let mut chapters = [default, tankobon, other_honyakuchimu, karapeji].concat();
	chapters.reverse();
	chapters
}

pub fn parse_page_list(pages: &[Value]) -> Vec<Page> {
	pages
		.iter()
		.filter_map(|item| {
			let url = item.get("url").and_then(Value::as_str)?.to_string();
			Some(Page {
				content: PageContent::url(url),
				..Default::default()
			})
		})
		.collect()
}
