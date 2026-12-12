use aidoku::{
	Chapter, ContentRating, Manga, MangaStatus, Page, PageContent, Viewer,
	alloc::{String, Vec, format, string::ToString, vec},
};
use serde_json::Value;

use crate::helper;

pub fn parse_manga_list(manga_list: &[Value]) -> Vec<Manga> {
	manga_list.iter().filter_map(parse_manga).collect()
}

pub fn parse_manga(manga: &Value) -> Option<Manga> {
	let id = manga.get("mangaId").and_then(|v| {
		v.as_i64()
			.map(|n| n.to_string())
			.or_else(|| v.as_str().map(str::to_string))
	})?;
	let cover = manga
		.get("mangaPicimageUrl")
		.and_then(Value::as_str)
		.filter(|s| !s.is_empty())
		.or_else(|| {
			manga
				.get("mangaCoverimageUrl")
				.and_then(Value::as_str)
				.filter(|s| !s.is_empty())
		})
		.map(str::to_string);
	let title = manga
		.get("mangaName")
		.and_then(Value::as_str)
		.unwrap_or_default()
		.to_string();
	let author = manga
		.get("mangaAuthor")
		.and_then(Value::as_str)
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let description = manga
		.get("mangaIntro")
		.and_then(Value::as_str)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let url = manga
		.get("shareUrl")
		.and_then(Value::as_str)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let tags: Vec<String> = manga
		.get("mangaTheme")
		.and_then(Value::as_str)
		.map(|theme| {
			theme
				.split(' ')
				.map(str::to_string)
				.filter(|category| !category.is_empty())
				.collect()
		})
		.unwrap_or_default();
	let status = match manga
		.get("mangaIsOver")
		.and_then(Value::as_i64)
		.unwrap_or(-1)
	{
		0 => MangaStatus::Ongoing,
		1 => MangaStatus::Completed,
		_ => MangaStatus::Unknown,
	};

	Some(Manga {
		key: id,
		title,
		cover,
		authors: author.map(|a| vec![a]),
		description,
		url,
		tags: (!tags.is_empty()).then_some(tags),
		status,
		content_rating: ContentRating::Safe,
		viewer: Viewer::RightToLeft,
		..Default::default()
	})
}

pub fn parse_chapter_list(manga: &Value) -> Vec<Chapter> {
	let mut chapters: Vec<Chapter> = Vec::new();
	for key in ["mangaWords", "mangaRolls", "mangaEpisode"] {
		if let Some(list) = manga.get(key).and_then(Value::as_array) {
			chapters.extend(parse_chapters(list));
		}
	}
	chapters.sort_by(|a, b| {
		a.chapter_number
			.unwrap_or(0.0)
			.total_cmp(&b.chapter_number.unwrap_or(0.0))
	});
	chapters.reverse();
	chapters
}

pub fn parse_chapters(chapter_list: &[Value]) -> Vec<Chapter> {
	let mut chapters: Vec<Chapter> = Vec::new();

	for item in chapter_list {
		let Some(id) = item.get("sectionId").and_then(|v| {
			v.as_i64()
				.map(|n| n.to_string())
				.or_else(|| v.as_str().map(str::to_string))
		}) else {
			continue;
		};
		let section_title = item
			.get("sectionTitle")
			.and_then(Value::as_str)
			.unwrap_or_default();
		let section_name = item
			.get("sectionName")
			.and_then(Value::as_str)
			.unwrap_or_default();
		let is_must_pay = item
			.get("isMustPay")
			.and_then(Value::as_i64)
			.unwrap_or_default();
		let title = if section_title.is_empty() {
			section_name.to_string()
		} else if is_must_pay == 0 {
			format!("{} {}", section_name, section_title)
		} else {
			format!("🔒 {} {}", section_name, section_title)
		};
		let chapter_number = item
			.get("sectionSort")
			.and_then(Value::as_f64)
			.unwrap_or_default() as f32;
		let url = helper::gen_chapter_url(&id);
		chapters.push(Chapter {
			key: id,
			title: Some(title),
			chapter_number: Some(chapter_number),
			url: Some(url),
			..Default::default()
		});
	}

	chapters
}

pub fn parse_page_list(chapter: &Value) -> Vec<Page> {
	let Some(list) = chapter.get("mangaSectionImages").and_then(Value::as_array) else {
		return Vec::new();
	};
	let Some(host) = chapter
		.get("hostList")
		.and_then(Value::as_array)
		.and_then(|arr| arr.first())
		.and_then(Value::as_str)
	else {
		return Vec::new();
	};
	let query = chapter
		.get("query")
		.and_then(Value::as_str)
		.unwrap_or_default();

	list.iter()
		.filter_map(|item| {
			let path = item.as_str()?;
			let url = format!("{}{}{}", host, path, query);
			Some(Page {
				content: PageContent::url(url),
				..Default::default()
			})
		})
		.collect()
}
