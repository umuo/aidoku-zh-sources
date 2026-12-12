use crate::helper;
use aidoku::{
	Chapter, ContentRating, Manga, MangaStatus, Page, PageContent, Viewer,
	alloc::{String, Vec, string::ToString, vec},
};
use serde_json::Value;

pub fn parse_manga_list(manga_list: &[Value]) -> Vec<Manga> {
	manga_list.iter().filter_map(parse_manga).collect()
}

pub fn parse_manga(manga: &Value) -> Option<Manga> {
	let id = manga.get("id").and_then(Value::as_str)?.to_string();
	let cover = manga
		.get("imageUrl")
		.and_then(Value::as_str)
		.map(str::to_string)
		.filter(|s| !s.is_empty());
	let title = manga
		.get("title")
		.and_then(Value::as_str)
		.unwrap_or_default()
		.to_string();
	let authors: Vec<String> = manga
		.get("authors")
		.and_then(Value::as_array)
		.map(|arr| {
			arr.iter()
				.filter_map(|author| author.get("name").and_then(Value::as_str))
				.map(str::to_string)
				.collect()
		})
		.unwrap_or_default();
	let url = helper::gen_manga_url(&id);
	let tags: Vec<String> = manga
		.get("categories")
		.and_then(Value::as_array)
		.map(|arr| {
			arr.iter()
				.filter_map(|category| category.get("name").and_then(Value::as_str))
				.map(str::to_string)
				.collect()
		})
		.unwrap_or_default();
	let status = match manga
		.get("status")
		.and_then(Value::as_str)
		.unwrap_or_default()
	{
		"ONGOING" => MangaStatus::Ongoing,
		"END" => MangaStatus::Completed,
		_ => MangaStatus::Unknown,
	};

	Some(Manga {
		key: id,
		title,
		cover,
		authors: (!authors.is_empty()).then_some(authors),
		url: Some(url),
		tags: (!tags.is_empty()).then_some(tags),
		status,
		content_rating: ContentRating::Safe,
		viewer: Viewer::RightToLeft,
		..Default::default()
	})
}

pub fn parse_chapter_list(manga_id: &str, chapter_list: &[Value]) -> Vec<Chapter> {
	let mut volumes: Vec<Chapter> = Vec::new();
	let mut chapters: Vec<Chapter> = Vec::new();

	for item in chapter_list {
		let Some(id) = item.get("id").and_then(Value::as_str).map(str::to_string) else {
			continue;
		};
		let serial = item
			.get("serial")
			.and_then(Value::as_str)
			.unwrap_or_default()
			.to_string();
		let chapter_type = item
			.get("type")
			.and_then(Value::as_str)
			.unwrap_or_default()
			.to_string();
		let url = helper::gen_chapter_url(manga_id, &id);

		if chapter_type == "book" {
			let volume_num = serial.parse::<f32>().unwrap_or(0.0);
			volumes.push(Chapter {
				key: id,
				title: Some(serial),
				volume_number: Some(volume_num),
				scanlators: Some(vec![chapter_type]),
				url: Some(url),
				..Default::default()
			});
		} else {
			let chapter_num = serial.parse::<f32>().unwrap_or(0.0);
			chapters.push(Chapter {
				key: id,
				title: Some(serial),
				chapter_number: Some(chapter_num),
				scanlators: Some(vec![chapter_type]),
				url: Some(url),
				..Default::default()
			});
		}
	}

	let mut all_chapters = volumes;
	all_chapters.extend(chapters);
	all_chapters.reverse();
	all_chapters
}

pub fn parse_page_list(manga_id: &str, chapter_id: &str, page_list: &[Value]) -> Vec<Page> {
	page_list
		.iter()
		.filter_map(|item| {
			let kid = item.get("kid").and_then(Value::as_str)?;
			let url = helper::gen_page_url(manga_id, chapter_id, kid);
			Some(Page {
				content: PageContent::url(url),
				..Default::default()
			})
		})
		.collect()
}
