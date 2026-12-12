use aidoku::{
	Chapter, ContentRating, Manga, MangaStatus, Page, PageContent, Viewer,
	alloc::{String, Vec, format, string::ToString},
};
use serde_json::Value;

use crate::helper;

pub fn has_more(data: &Value) -> bool {
	let page = data.get("page").and_then(Value::as_i64).unwrap_or(0);
	let pages = data.get("pages").and_then(Value::as_i64).unwrap_or(0);
	pages > page
}

pub fn parse_manga_list(manga_list: &[Value]) -> Vec<Manga> {
	manga_list.iter().filter_map(parse_manga).collect()
}

pub fn parse_manga(manga: &Value) -> Option<Manga> {
	let manga = manga
		.get("comic")
		.filter(|v| v.is_object())
		.unwrap_or(manga);
	let id = manga.get("_id").and_then(Value::as_str)?.to_string();
	let cover = manga.get("thumb").and_then(|thumb| {
		let host = thumb.get("fileServer").and_then(Value::as_str)?;
		let path = thumb.get("path").and_then(Value::as_str)?;
		Some(format!("{}/static/{}", host, path))
	});
	let title = manga
		.get("title")
		.and_then(Value::as_str)
		.unwrap_or_default()
		.to_string();
	let authors: Vec<String> = manga
		.get("author")
		.and_then(Value::as_str)
		.map(|author| {
			author
				.split('&')
				.map(|a| a.trim().to_string())
				.filter(|s| !s.is_empty())
				.collect()
		})
		.unwrap_or_default();
	let description = manga
		.get("description")
		.and_then(Value::as_str)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let url = helper::gen_manga_url(&id);
	let tags: Vec<String> = manga
		.get("categories")
		.and_then(Value::as_array)
		.map(|arr| {
			arr.iter()
				.filter_map(Value::as_str)
				.map(str::to_string)
				.collect()
		})
		.unwrap_or_default();
	let status = if manga
		.get("finished")
		.and_then(Value::as_bool)
		.unwrap_or(false)
	{
		MangaStatus::Completed
	} else {
		MangaStatus::Ongoing
	};
	let viewer = if tags.iter().any(|c| c == "WEBTOON") {
		Viewer::Webtoon
	} else {
		Viewer::RightToLeft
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
		content_rating: ContentRating::NSFW,
		viewer,
		..Default::default()
	})
}

pub fn parse_chapter_list(manga_id: &str, chapter_list: &[Value]) -> Vec<Chapter> {
	let mut chapters: Vec<Chapter> = Vec::new();

	for item in chapter_list {
		let Some(order) = item.get("order").and_then(Value::as_i64) else {
			continue;
		};
		let id = order.to_string();
		let title = item
			.get("title")
			.and_then(Value::as_str)
			.unwrap_or_default()
			.to_string();
		let url = helper::gen_chapter_url(manga_id, &id);
		chapters.push(Chapter {
			key: id,
			title: Some(title),
			chapter_number: Some(order as f32),
			url: Some(url),
			..Default::default()
		});
	}

	chapters
}

pub fn parse_page_list(page_list: &[Value]) -> Vec<Page> {
	page_list
		.iter()
		.filter_map(|item| {
			let media = item.get("media")?;
			let host = media.get("fileServer").and_then(Value::as_str)?;
			let path = media.get("path").and_then(Value::as_str)?;
			let url = format!("{}/static/{}", host, path);
			Some(Page {
				content: PageContent::url(url),
				..Default::default()
			})
		})
		.collect()
}
