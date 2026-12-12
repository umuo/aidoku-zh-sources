use aidoku::{
	AidokuError, Result,
	alloc::{String, Vec, format, string::ToString},
	helpers::uri::encode_uri,
	imports::{defaults::defaults_get, net::Request},
};
use md5::compute;
use serde_json::Value;

const WWW_URL: &str = "https://www.manhuaren.com";
const API_URL: &str = "https://mangaapi.manhuaren.com";
const GSN_KEY: &str = "4e0a48e1c0b54041bce9c8f0e036124d";

pub fn md5(text: &str) -> String {
	format!("{:x}", compute(text))
}

pub fn get_json(url: &str) -> Result<Value> {
	let token = defaults_get::<String>("token").unwrap_or_default();
	let text = Request::get(url)?
		.header("Authorization", &format!("YINGQISTS2 {}", token))
		.string()?;
	serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))
}

pub fn gen_gsn_hash(mut params: Vec<(String, String)>) -> String {
	let mut hash = String::new();

	params.sort_by(|a, b| a.0.cmp(&b.0));
	hash.push_str(GSN_KEY);
	hash.push_str("GET");

	for (key, value) in params {
		hash.push_str(&key);
		hash.push_str(&encode_uri(&value));
	}

	hash.push_str(GSN_KEY);

	md5(&hash)
}

pub fn gen_query_string(mut params: Vec<(String, String)>) -> String {
	let uid = defaults_get::<String>("uid").unwrap_or_default();

	params.push((String::from("gak"), String::from("ios_manhuaren2")));
	params.push((String::from("gft"), String::from("json")));
	params.push((String::from("gui"), uid));
	let gsn = gen_gsn_hash(params.clone());
	params.push((String::from("gsn"), gsn));

	params
		.into_iter()
		.map(|(k, v)| format!("{}={}", encode_uri(&k), encode_uri(&v)))
		.collect::<Vec<String>>()
		.join("&")
}

pub fn gen_explore_url(category: &str, status: &str, sort: &str, page: i32) -> String {
	let params = aidoku::alloc::vec![
		(String::from("subCategoryType"), String::from("0")),
		(String::from("subCategoryId"), category.to_string()),
		(String::from("status"), status.to_string()),
		(String::from("sort"), sort.to_string()),
		(String::from("start"), ((page - 1) * 20).to_string()),
		(String::from("limit"), String::from("20")),
	];

	format!(
		"{}/v2/manga/getCategoryMangas?{}",
		API_URL,
		gen_query_string(params)
	)
}

pub fn gen_search_url(query: &str, page: i32) -> String {
	let params = aidoku::alloc::vec![
		(String::from("keywords"), query.to_string()),
		(String::from("start"), ((page - 1) * 20).to_string()),
		(String::from("limit"), String::from("20")),
	];

	format!(
		"{}/v1/search/getSearchManga?{}",
		API_URL,
		gen_query_string(params)
	)
}

pub fn gen_manga_details_url(id: &str) -> String {
	let params = aidoku::alloc::vec![(String::from("mangaId"), id.to_string())];

	format!(
		"{}/v1/manga/getDetail?{}",
		API_URL,
		gen_query_string(params)
	)
}

pub fn gen_chapter_url(chapter_id: &str) -> String {
	format!("{}/m{}/", WWW_URL, chapter_id)
}

pub fn gen_page_list_url(manga_id: &str, chapter_id: &str) -> String {
	let params = aidoku::alloc::vec![
		(String::from("mangaId"), manga_id.to_string()),
		(String::from("mangaSectionId"), chapter_id.to_string()),
		(String::from("netType"), String::from("3")),
		(String::from("loadreal"), String::from("1")),
		(String::from("imageQuality"), String::from("2")),
	];

	format!("{}/v1/manga/getRead?{}", API_URL, gen_query_string(params))
}
