use aidoku::{
	ContentRating, Manga, MangaStatus, Viewer,
	alloc::{String, Vec, string::ToString, vec},
};
use serde_json::Value;

use crate::helper;

pub fn parse_manga_list(manga_list: &[Value]) -> Vec<Manga> {
	manga_list.iter().filter_map(parse_manga).collect()
}

pub fn parse_manga(manga: &Value) -> Option<Manga> {
	let id = manga.get("Bid").and_then(|v| {
		v.as_i64()
			.map(|n| n.to_string())
			.or_else(|| v.as_str().map(str::to_string))
	})?;
	let cover = helper::gen_cover_url(&id);
	let title = manga
		.get("Bookname")
		.and_then(Value::as_str)
		.unwrap_or_default()
		.to_string();
	let author = manga
		.get("Author")
		.and_then(Value::as_str)
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(str::to_string);
	let url = helper::gen_manga_url(&id);
	let tags: Vec<String> = manga
		.get("Ptag")
		.and_then(Value::as_str)
		.map(|ptag| {
			ptag.split(' ')
				.map(str::to_string)
				.filter(|s| !s.is_empty())
				.collect()
		})
		.unwrap_or_default();

	Some(Manga {
		key: id,
		title,
		cover: Some(cover),
		authors: author.map(|a| vec![a]),
		url: Some(url),
		tags: (!tags.is_empty()).then_some(tags),
		status: MangaStatus::Completed,
		content_rating: ContentRating::NSFW,
		viewer: Viewer::RightToLeft,
		..Default::default()
	})
}
