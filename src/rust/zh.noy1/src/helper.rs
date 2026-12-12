use aidoku::{
	AidokuError, Result,
	alloc::{String, format, string::ToString},
	helpers::uri::encode_uri,
	imports::{
		defaults::{DefaultValue, defaults_get, defaults_set},
		net::Request,
	},
};
use serde_json::Value;

pub const WWW_URL: &str = "https://noy1.top";
const PIC_URL: &str = "https://img.noy.asia";

pub fn explore(tag: &str, sort: &str, page: i32) -> Result<Value> {
	let url = if tag.is_empty() {
		format!("{}/api/booklist_v2", WWW_URL)
	} else {
		format!("{}/api/search_v2", WWW_URL)
	};
	let body = if tag.is_empty() {
		format!("page={}", page)
	} else {
		format!(
			"info={}&type=tag&sort={}&page={}",
			encode_uri(tag),
			sort,
			page
		)
	};

	get_json(&url, &body)
}

pub fn search(keyword: &str, page: i32) -> Result<Value> {
	let url = format!("{}/api/search_v2", WWW_URL);
	let body = format!(
		"info={}&type=de&sort=bid&page={}",
		encode_uri(keyword),
		page
	);

	get_json(&url, &body)
}

pub fn rank(name: &str, level: &str, page: i32) -> Result<Value> {
	let url = format!("{}/api/{}", WWW_URL, name);
	let body = if !level.is_empty() {
		format!("page={}&type={}", page, level)
	} else {
		format!("page={}", page)
	};

	get_json(&url, &body)
}

pub fn details(manga_id: &str) -> Result<Value> {
	let url = format!("{}/api/getbookinfo", WWW_URL);
	let body = format!("bid={}", manga_id);

	get_json(&url, &body)
}

fn build_post_request(url: &str, session: &str) -> Result<Request> {
	Ok(Request::post(url)?
		.header("Content-Type", "application/x-www-form-urlencoded")
		.header("Cookie", &format!("NOY_SESSION={}", session)))
}

pub fn login() -> Result<String> {
	let url = format!("{}/api/login", WWW_URL);
	let username = defaults_get::<String>("username").unwrap_or_default();
	let password = defaults_get::<String>("password").unwrap_or_default();

	if username.is_empty() || password.is_empty() {
		return Err(AidokuError::message("Missing username or password"));
	}

	let body = format!(
		"user={}&pass={}",
		encode_uri(&username),
		encode_uri(&password)
	);
	let response = build_post_request(&url, "")?.body(body.as_bytes()).send()?;

	if response.status_code() != 200 {
		return Err(AidokuError::message("Login failed"));
	}

	let cookie_header = response
		.get_header("set-cookie")
		.ok_or_else(|| AidokuError::message("Missing set-cookie header"))?;
	let session = cookie_header
		.split_once("NOY_SESSION=")
		.map(|(_, rest)| rest.split(';').next().unwrap_or(rest))
		.filter(|s| !s.is_empty())
		.ok_or_else(|| AidokuError::message("Missing NOY_SESSION cookie"))?
		.to_string();

	defaults_set("session", DefaultValue::String(session.clone()));

	Ok(session)
}

pub fn get_json(url: &str, body: &str) -> Result<Value> {
	let mut session = defaults_get::<String>("session").unwrap_or_default();
	if session.is_empty() {
		session = login()?;
	}

	let response = build_post_request(url, &session)?
		.body(body.as_bytes())
		.send()?;

	if response.status_code() == 401 {
		let new_session = login()?;
		let text = build_post_request(url, &new_session)?
			.body(body.as_bytes())
			.string()?;
		return serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()));
	}

	let text = response.get_string()?;
	let json: Value =
		serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))?;

	let needs_login = json
		.as_array()
		.and_then(|arr| arr.first())
		.and_then(Value::as_str)
		== Some("login");

	if needs_login {
		let new_session = login()?;
		let retry_text = build_post_request(url, &new_session)?
			.body(body.as_bytes())
			.string()?;
		serde_json::from_str(&retry_text).map_err(|e| AidokuError::message(e.to_string()))
	} else {
		Ok(json)
	}
}

pub fn gen_cover_url(manga_id: &str) -> String {
	format!("{}/{}/m1.webp", PIC_URL, manga_id)
}

pub fn gen_manga_url(manga_id: &str) -> String {
	format!("{}/#/book/{}", WWW_URL, manga_id)
}

pub fn gen_chapter_url(manga_id: &str) -> String {
	format!("{}/#/read/{}", WWW_URL, manga_id)
}

pub fn gen_page_url(manga_id: &str, page: i32) -> String {
	format!("{}/{}/{}.webp", PIC_URL, manga_id, page)
}
