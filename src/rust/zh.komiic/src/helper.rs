use aidoku::{
	AidokuError, Result,
	alloc::{String, format, string::ToString},
	imports::{defaults::defaults_get, net::Request},
};
use serde_json::{Value, json};

const WWW_URL: &str = "https://komiic.com";
const API_URL: &str = "https://komiic.com/api/query";

pub fn gen_manga_url(id: &str) -> String {
	format!("{}/comic/{}", WWW_URL, id)
}

pub fn gen_chapter_url(manga_id: &str, chapter_id: &str) -> String {
	format!(
		"{}/comic/{}/chapter/{}/images/all",
		WWW_URL, manga_id, chapter_id
	)
}

pub fn gen_page_url(manga_id: &str, chapter_id: &str, page_id: &str) -> String {
	format!(
		"{}/api/image/{}?mangaId={}&chapterId={}",
		WWW_URL, page_id, manga_id, chapter_id
	)
}

pub fn gen_referer(image_url: &str) -> String {
	if image_url.starts_with(WWW_URL) {
		if let Some((_, query)) = image_url.split_once('?') {
			let mut manga_id = None;
			let mut chapter_id = None;
			for pair in query.split('&') {
				if let Some(value) = pair.strip_prefix("mangaId=") {
					manga_id = Some(value);
				} else if let Some(value) = pair.strip_prefix("chapterId=") {
					chapter_id = Some(value);
				}
			}
			if let (Some(manga_id), Some(chapter_id)) = (manga_id, chapter_id) {
				return gen_chapter_url(manga_id, chapter_id);
			}
		}
	}
	WWW_URL.to_string()
}

pub fn get_cookie() -> String {
	defaults_get::<String>("cookie").unwrap_or_default()
}

pub fn get_json(body: &Value) -> Result<Value> {
	let payload = serde_json::to_string(body).map_err(|e| AidokuError::message(e.to_string()))?;
	let mut request = Request::post(API_URL)?
		.body(payload.as_bytes())
		.header("Content-Type", "application/json");

	let cookie = get_cookie();
	if !cookie.is_empty() {
		request = request.header("Cookie", &cookie);
	}

	let text = request.string()?;
	serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))
}

pub fn gen_category_body(category: &str, status: &str, order_by: &str, page: i32) -> Value {
	let category_ids = if category.is_empty() {
		json!([])
	} else {
		json!([category])
	};
	json!({
		"operationName": "comicByCategories",
		"query": "query comicByCategories($categoryId: [ID!]!, $pagination: Pagination!) {\n  comicByCategories(categoryId: $categoryId, pagination: $pagination) {\n    id\n    title\n    status\n    year\n    imageUrl\n    authors {\n      id\n      name\n      __typename\n    }\n    categories {\n      id\n      name\n      __typename\n    }\n    dateUpdated\n    monthViews\n    views\n    favoriteCount\n    lastBookUpdate\n    lastChapterUpdate\n    __typename\n  }\n}\n",
		"variables": {
			"categoryId": category_ids,
			"pagination": {
				"asc": false,
				"limit": 20,
				"offset": (page - 1) * 20,
				"orderBy": order_by,
				"status": status
			}
		}
	})
}

pub fn gen_recent_update_body(page: i32) -> Value {
	json!({
		"operationName": "recentUpdate",
		"query": "query recentUpdate($pagination: Pagination!) {\n  recentUpdate(pagination: $pagination) {\n    id\n    title\n    status\n    year\n    imageUrl\n    authors {\n      id\n      name\n      __typename\n    }\n    categories {\n      id\n      name\n      __typename\n    }\n    dateUpdated\n    monthViews\n    views\n    favoriteCount\n    lastBookUpdate\n    lastChapterUpdate\n    __typename\n  }\n}\n",
		"variables": {
			"pagination": {
				"asc": true,
				"limit": 20,
				"offset": (page - 1) * 20,
				"orderBy": "DATE_UPDATED"
			}
		}
	})
}

pub fn gen_hot_body(order_by: &str, page: i32) -> Value {
	json!({
		"operationName": "hotComics",
		"query": "query hotComics($pagination: Pagination!) {\n  hotComics(pagination: $pagination) {\n    id\n    title\n    status\n    year\n    imageUrl\n    authors {\n      id\n      name\n      __typename\n    }\n    categories {\n      id\n      name\n      __typename\n    }\n    dateUpdated\n    monthViews\n    views\n    favoriteCount\n    lastBookUpdate\n    lastChapterUpdate\n    __typename\n  }\n}\n",
		"variables": {
			"pagination": {
				"asc": true,
				"limit": 20,
				"offset": (page - 1) * 20,
				"orderBy": order_by,
				"status": ""
			}
		}
	})
}

pub fn gen_search_body(query: &str) -> Value {
	json!({
		"operationName": "searchComicAndAuthorQuery",
		"query": "query searchComicAndAuthorQuery($keyword: String!) {\n  searchComicsAndAuthors(keyword: $keyword) {\n    comics {\n      id\n      title\n      status\n      year\n      imageUrl\n      authors {\n        id\n        name\n        __typename\n      }\n      categories {\n        id\n        name\n        __typename\n      }\n      dateUpdated\n      monthViews\n      views\n      favoriteCount\n      lastBookUpdate\n      lastChapterUpdate\n      __typename\n    }\n    authors {\n      id\n      name\n      chName\n      enName\n      wikiLink\n      comicCount\n      views\n      __typename\n    }\n    __typename\n  }\n}\n",
		"variables": {
			"keyword": query
		}
	})
}

pub fn gen_id_body(id: &str) -> Value {
	json!({
		"operationName": "comicById",
		"query": "query comicById($comicId: ID!) {\n  comicById(comicId: $comicId) {\n    id\n    title\n    status\n    year\n    imageUrl\n    authors {\n      id\n      name\n      __typename\n    }\n    categories {\n      id\n      name\n      __typename\n    }\n    dateCreated\n    dateUpdated\n    views\n    favoriteCount\n    lastBookUpdate\n    lastChapterUpdate\n    __typename\n  }\n}\n",
		"variables": {
			"comicId": id
		}
	})
}

pub fn gen_chapter_body(id: &str) -> Value {
	json!({
		"operationName": "chapterByComicId",
		"query": "query chapterByComicId($comicId: ID!) {\n  chaptersByComicId(comicId: $comicId) {\n    id\n    serial\n    type\n    dateCreated\n    dateUpdated\n    size\n    __typename\n  }\n}\n",
		"variables": {
			"comicId": id
		}
	})
}

pub fn gen_images_body(id: &str) -> Value {
	json!({
		"operationName": "imagesByChapterId",
		"query": "query imagesByChapterId($chapterId: ID!) {\n  imagesByChapterId(chapterId: $chapterId) {\n    id\n    kid\n    height\n    width\n    __typename\n  }\n}\n",
		"variables": {
			"chapterId": id
		}
	})
}
