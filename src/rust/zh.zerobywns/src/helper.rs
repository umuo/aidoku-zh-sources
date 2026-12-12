use aidoku::{
	AidokuError, Result,
	alloc::{String, Vec},
	imports::{
		defaults::{DefaultValue, defaults_get, defaults_set},
		html::Document,
		net::Request,
	},
	prelude::*,
};

const DEFAULT_URL: &str = "http://www.zerobyw33.com";

// 页面和图片均沿用 Aidoku 的浏览器 UA/Cookie，不覆盖客户端验证状态。
pub fn apply_image_headers(request: Request) -> Request {
	let referer = format!("{}/", get_url().trim_end_matches('/'));
	request.header("Referer", &referer)
}

fn handle_cookie_header(cookie_header: &str) -> String {
	cookie_header
		.replace(',', ";")
		.split(';')
		.filter(|item| item.contains("Ckng"))
		.map(str::trim)
		.collect::<Vec<&str>>()
		.join(";")
}

fn get_default(key: &str) -> String {
	defaults_get::<String>(key).unwrap_or_default()
}

pub fn get_url() -> String {
	let url = get_default("url");
	if url.trim().is_empty() {
		return String::from(DEFAULT_URL);
	}
	match url.trim_end_matches('/') {
		"http://www.zerobywav.com" | "https://www.zerobywav.com" => String::from(DEFAULT_URL),
		_ => url,
	}
}

pub fn get_html(url: String) -> Result<Document> {
	let default_cookie = get_default("cookie");
	let mut request = Request::get(&url)?;
	if !default_cookie.is_empty() {
		request = request.header("Cookie", &default_cookie);
	}
	let response = request.send()?;
	let cookie_header = response.get_header("set-cookie").unwrap_or_default();
	let html = response.get_html()?;

	if html
		.select_first("#main_message #messagetext>p")
		.and_then(|node| node.text())
		.map(|text| text.contains("仅限用户观看，请先登录"))
		.unwrap_or(false)
	{
		let username = get_default("username");
		let password = get_default("password");
		if username.is_empty() || password.is_empty() {
			return Err(AidokuError::message("Login required"));
		}

		let formhash = html
			.select_first("input[name=formhash]")
			.and_then(|node| node.attr("value"))
			.unwrap_or_default();
		let login_cookie = handle_cookie_header(&cookie_header);
		let body = format!(
			"username={username}&cookietime=2592000&password={password}&formhash={formhash}&quickforward=yes&handlekey=ls"
		);
		let login_url = format!(
			"{}/member.php?mod=logging&action=login&loginsubmit=yes&infloat=yes&lssubmit=yes&inajax=1",
			get_url()
		);
		let login_response = Request::post(&login_url)?
			.header("Content-Type", "application/x-www-form-urlencoded")
			.header("Cookie", &login_cookie)
			.body(body.as_bytes())
			.send()?;
		let new_cookie_header = login_response.get_header("set-cookie").unwrap_or_default();
		if !new_cookie_header.contains("auth") {
			return Err(AidokuError::message("Login failed"));
		}
		let new_cookie = handle_cookie_header(&new_cookie_header);
		defaults_set("cookie", DefaultValue::String(new_cookie));
		return get_html(url);
	}

	Ok(html)
}
