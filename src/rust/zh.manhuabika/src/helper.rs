use aidoku::{
	AidokuError, Result,
	alloc::{String, format, string::ToString},
	helpers::uri::encode_uri,
	imports::{
		defaults::{DefaultValue, defaults_get, defaults_set},
		net::{HttpMethod, Request},
		std::current_date,
	},
};
use md5::compute;
use serde_json::{Value, json};

use crate::crypto;

const KEY: &[u8; 63] = br"~d}$Q7$eIni=V)9\RK/P.RM4;9[7|@/CA}b~OW!3?EV`:<>M7pddUBL5n|0/*Cn";
const API_KEY: &str = "C69BAF41DA5ABD1FFEDC6D2FEA56B";

const WWW_URL: &str = "https://manhuabika.com";
const API_URL: &str = "https://picaapi.picacomic.com";

pub fn gen_time() -> String {
	current_date().to_string()
}

pub fn gen_nonce(time: &str) -> String {
	format!("{:x}", compute(time))
}

pub fn gen_signature(url: &str, time: &str, nonce: &str, method: &str) -> String {
	let prefix = format!("{}/", API_URL);
	let path = url.strip_prefix(&prefix).unwrap_or(url);
	let text = format!("{}{}{}{}{}", path, time, nonce, method, API_KEY).to_ascii_lowercase();
	crypto::encrypt(text.as_bytes(), KEY)
}

fn build_signed_request(url: &str, method: HttpMethod, authorization: &str) -> Result<Request> {
	let time = gen_time();
	let nonce = gen_nonce(&time);
	let method_str = match method {
		HttpMethod::Post => "POST",
		_ => "GET",
	};
	let signature = gen_signature(url, &time, &nonce, method_str);

	Ok(Request::new(url, method)?
		.header("api-key", API_KEY)
		.header("app-build-version", "45")
		.header("app-channel", "1")
		.header("app-platform", "android")
		.header("app-uuid", "defaultUuid")
		.header("app-version", "2.2.1.3.3.4")
		.header("image-quality", "original")
		.header("time", &time)
		.header("nonce", &nonce)
		.header("signature", &signature)
		.header("Accept", "application/vnd.picacomic.com.v1+json")
		.header("Authorization", authorization)
		.header("Content-Type", "application/json; charset=UTF-8")
		.header("User-Agent", "okhttp/3.8.1"))
}

pub fn gen_request(url: &str, method: HttpMethod) -> Result<Request> {
	let token = defaults_get::<String>("token").unwrap_or_default();
	let authorization = if !url.contains("sign-in") && token.is_empty() {
		login()?
	} else {
		token
	};
	build_signed_request(url, method, &authorization)
}

pub fn login() -> Result<String> {
	let username = defaults_get::<String>("username").unwrap_or_default();
	let password = defaults_get::<String>("password").unwrap_or_default();

	if username.is_empty() || password.is_empty() {
		return Err(AidokuError::message("Missing username or password"));
	}

	let body = serde_json::to_string(&json!({
		"email": username,
		"password": password,
	}))
	.map_err(|e| AidokuError::message(e.to_string()))?;

	let response = build_signed_request(&gen_login_url(), HttpMethod::Post, "")?
		.body(body.as_bytes())
		.send()?;

	if response.status_code() != 200 {
		return Err(AidokuError::message("Login failed"));
	}

	let text = response.get_string()?;
	let json: Value =
		serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))?;
	let token = json
		.get("data")
		.and_then(|v| v.get("token"))
		.and_then(Value::as_str)
		.ok_or_else(|| AidokuError::message("Missing login token"))?
		.to_string();

	defaults_set("token", DefaultValue::String(token.clone()));

	Ok(token)
}

pub fn search(keyword: &str, page: i32) -> Result<Value> {
	let url = gen_search_url(page);
	let body = serde_json::to_string(&json!({
		"keyword": keyword,
		"sort": "dd",
	}))
	.map_err(|e| AidokuError::message(e.to_string()))?;

	let response = gen_request(&url, HttpMethod::Post)?
		.body(body.as_bytes())
		.send()?;

	let text = if response.status_code() == 401 {
		let token = login()?;
		build_signed_request(&url, HttpMethod::Post, &token)?
			.body(body.as_bytes())
			.string()?
	} else {
		response.get_string()?
	};

	serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))
}

pub fn gen_login_url() -> String {
	format!("{}/auth/sign-in", API_URL)
}

pub fn gen_explore_url(category: &str, sort: &str, page: i32) -> String {
	if category.is_empty() {
		format!("{}/comics?page={}&s={}", API_URL, page, sort)
	} else {
		format!(
			"{}/comics?page={}&c={}&s={}",
			API_URL,
			page,
			encode_uri(category),
			sort,
		)
	}
}

pub fn gen_rank_url(time: &str) -> String {
	format!("{}/comics/leaderboard?tt={}&ct=VC", API_URL, time)
}

pub fn gen_random_url() -> String {
	format!("{}/comics/random", API_URL)
}

pub fn gen_search_url(page: i32) -> String {
	format!("{}/comics/advanced-search?page={}&s=dd", API_URL, page)
}

pub fn gen_manga_url(id: &str) -> String {
	format!("{}/pcomicview/?cid={}", WWW_URL, id)
}

pub fn gen_manga_details_url(id: &str) -> String {
	format!("{}/comics/{}", API_URL, id)
}

pub fn gen_chapter_list_url(id: &str, page: i32) -> String {
	format!("{}/comics/{}/eps?page={}", API_URL, id, page)
}

pub fn gen_chapter_url(manga_id: &str, chapter_id: &str) -> String {
	format!(
		"{}/pchapter/?cid={}&chapter={}",
		WWW_URL, manga_id, chapter_id
	)
}

pub fn gen_page_list_url(manga_id: &str, chapter_id: &str, page: i32) -> String {
	format!(
		"{}/comics/{}/order/{}/pages?page={}",
		API_URL, manga_id, chapter_id, page
	)
}

pub fn get_json(url: &str) -> Result<Value> {
	let response = gen_request(url, HttpMethod::Get)?.send()?;

	let text = if response.status_code() == 401 {
		let token = login()?;
		build_signed_request(url, HttpMethod::Get, &token)?.string()?
	} else {
		response.get_string()?
	};

	serde_json::from_str(&text).map_err(|e| AidokuError::message(e.to_string()))
}
