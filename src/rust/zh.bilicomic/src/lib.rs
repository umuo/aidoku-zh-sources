#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, ImageRequestProvider, Listing, ListingProvider, Manga,
	MangaPageResult, MangaStatus, Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};
use regex::Regex;

const BASE_URL: &str = "https://www.bilimanga.net";
const UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.6 Mobile/15E148 Safari/604.1";

const FILTER_ORDER: [&str; 10] = [
	"weekvisit",
	"monthvisit",
	"weekvote",
	"monthvote",
	"weekflower",
	"monthflower",
	"words",
	"goodnum",
	"lastupdate",
	"postdate",
];

fn gen_request(url: &str) -> Result<Request> {
	Ok(Request::get(url)?
		.header("Origin", BASE_URL)
		.header("User-Agent", UA)
		.header("Accept-Language", "zh-CN,zh;q=0.9")
		.header("Cookie", "night=0"))
}

fn extract_chapter_number(title: &str) -> Option<f32> {
	let re = Regex::new(
		r"(?:第\s*)([\d０-９]+(?:\.[\d０-９]+)?)|([\d０-９]+(?:\.[\d０-９]+)?)\s*(?:话|話|章|回|卷|册|冊)",
	)
	.ok()?;
	if let Some(captures) = re.captures(title) {
		if let Some(num_match) = captures.get(1).or_else(|| captures.get(2)) {
			let num_str: String = num_match
				.as_str()
				.chars()
				.map(|c| match c {
					'０' => '0',
					'１' => '1',
					'２' => '2',
					'３' => '3',
					'４' => '4',
					'５' => '5',
					'６' => '6',
					'７' => '7',
					'８' => '8',
					'９' => '9',
					'．' => '.',
					other => other,
				})
				.collect();
			if let Ok(num) = num_str.parse::<f32>() {
				return Some(num);
			}
		}
	}
	None
}

fn id_from_href(href: &str) -> Option<String> {
	href.split('/')
		.filter(|s| !s.is_empty())
		.next_back()
		.map(|s| s.replace(".html", ""))
		.filter(|s| !s.is_empty())
}

fn parse_book_list(html: &aidoku::imports::html::Document) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(".book-li>a") {
		for item in items {
			let href = item.attr("href").unwrap_or_default();
			let Some(key) = id_from_href(&href) else {
				continue;
			};
			let cover = item
				.select_first(".book-cover>img")
				.and_then(|node| node.attr("data-src"))
				.filter(|s| !s.is_empty());
			let title = item
				.select_first(".book-title")
				.and_then(|node| node.text())
				.unwrap_or_default();
			entries.push(Manga {
				key,
				cover,
				title,
				..Default::default()
			});
		}
	}
	entries
}

struct BiliComic;

impl Source for BiliComic {
	fn new() -> Self {
		Self
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		let query = query.unwrap_or_default();
		let mut tagid = String::from("0");
		let mut sortid = String::from("0");
		let mut rgroupid = String::from("0");
		let mut order = String::from("lastupdate");
		let mut anime = String::from("0");
		let mut quality = String::from("0");
		let mut isfull = String::from("0");
		let mut update = String::from("0");

		for filter in filters {
			match filter {
				FilterValue::Select { id, value } => {
					if value.is_empty() {
						continue;
					}
					match id.as_str() {
						"tagid" => {
							tagid = value;
						}
						"sortid" => {
							sortid = value;
						}
						"rgroupid" => {
							rgroupid = value;
						}
						"anime" => {
							anime = value;
						}
						"quality" => {
							quality = value;
						}
						"isfull" => {
							isfull = value;
						}
						"update" => {
							update = value;
						}
						_ => continue,
					}
				}
				FilterValue::Sort { index, .. } => {
					if let Some(o) = FILTER_ORDER.get(index as usize) {
						order = (*o).to_string();
					}
				}
				_ => continue,
			}
		}

		let url = if query.is_empty() {
			// 使用站点当前参数格式，新增筛选项沿用站点默认值。
			format!(
				"{BASE_URL}/filter/{order}_{tagid}_{isfull}_{anime}_{rgroupid}_{sortid}_{update}_{quality}_{page}_0_0_0.html"
			)
		} else {
			format!(
				"{BASE_URL}/search/{}_{page}.html",
				encode_uri(query.as_str())
			)
		};
		let html = gen_request(&url)?
			.header("Referer", &format!("{BASE_URL}/search.html"))
			.html()?;
		let link = html.select_first("#pagelink");
		let has_next_page = if query.is_empty() {
			let cur = link
				.as_ref()
				.and_then(|n| n.select_first("strong"))
				.and_then(|n| n.text())
				.unwrap_or_default();
			let last = link
				.as_ref()
				.and_then(|n| n.select_first(".last"))
				.and_then(|n| n.text())
				.unwrap_or_default();
			cur != last
		} else {
			link.as_ref()
				.and_then(|n| n.select_first(".next"))
				.and_then(|n| n.attr("href"))
				.unwrap_or_default()
				!= "#"
		};

		let alternate_url = html
			.select_first("link[rel='alternate']")
			.and_then(|node| node.attr("href"))
			.unwrap_or_default();
		let entries = if alternate_url.contains("detail") {
			let mut list = Vec::new();
			if let Some(key) = id_from_href(&alternate_url) {
				let cover = html
					.select_first(".book-cover")
					.and_then(|node| node.attr("src"))
					.filter(|s| !s.is_empty());
				let title = html
					.select_first("h1.book-title")
					.and_then(|node| node.text())
					.unwrap_or_default();
				list.push(Manga {
					key,
					cover,
					title,
					..Default::default()
				});
			}
			list
		} else {
			parse_book_list(&html)
		};

		Ok(MangaPageResult {
			entries,
			has_next_page,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		let id = manga.key.clone();
		if needs_details {
			let url = format!("{BASE_URL}/detail/{id}.html");
			let html = gen_request(&url)?.html()?;
			manga.cover = html
				.select_first(".book-cover")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty());
			if let Some(title) = html
				.select_first("h1.book-title")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let authors: Vec<String> = html
				.select(".authorname,.illname")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.authors = (!authors.is_empty()).then_some(authors);
			manga.description = html
				.select_first(".book-summary>content")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty());
			let tags: Vec<String> = html
				.select(".tag-small-group>.tag-small>a")
				.map(|items| {
					items
						.into_iter()
						.filter_map(|node| node.text())
						.filter(|s| !s.is_empty())
						.collect()
				})
				.unwrap_or_default();
			manga.tags = (!tags.is_empty()).then_some(tags);
			let status_text = html
				.select_first(".book-layout-inline")
				.and_then(|node| node.text())
				.unwrap_or_default();
			let first_segment = status_text
				.trim()
				.split('|')
				.next()
				.unwrap_or_default()
				.trim();
			manga.status = match first_segment {
				"連載" => MangaStatus::Ongoing,
				"完結" => MangaStatus::Completed,
				_ => MangaStatus::Unknown,
			};
			manga.url = Some(url);
			manga.content_rating = ContentRating::Safe;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			let url = format!("{BASE_URL}/read/{id}/catalog");
			let html = gen_request(&url)?.html()?;
			let mut chapters = Vec::new();
			if let Some(volumes) = html.select(".catalog-volume") {
				for volume in volumes {
					let volume_title = volume
						.select_first("h3")
						.and_then(|node| node.text())
						.unwrap_or_default();
					let volume_num = extract_chapter_number(&volume_title);
					let mut has_javascript_link = false;
					let mut has_links = false;
					if let Some(links) = volume.select(".chapter-li-a") {
						for link in links {
							has_links = true;
							let href = link.attr("href").unwrap_or_default();
							if href.starts_with("javascript:") {
								has_javascript_link = true;
								break;
							}
						}
					}
					if !has_links {
						continue;
					}
					if has_javascript_link {
						let vol_href = volume
							.select_first(".volume-cover-img")
							.and_then(|node| node.attr("href"))
							.unwrap_or_default();
						let vol_url = format!("{BASE_URL}{vol_href}");
						let vol_html = gen_request(&vol_url)?.html()?;
						if let Some(items) = vol_html.select(".catalog-volume .chapter-li-a") {
							for item in items {
								let chapter_href = item.attr("href").unwrap_or_default();
								let Some(chapter_key) = id_from_href(&chapter_href) else {
									continue;
								};
								let title = item
									.select_first("span")
									.and_then(|node| node.text())
									.unwrap_or_default();
								let chapter_num = extract_chapter_number(&title)
									.unwrap_or(chapters.len() as f32 + 1.0);
								chapters.push(Chapter {
									key: chapter_key,
									title: (!title.is_empty()).then_some(title),
									volume_number: volume_num,
									chapter_number: Some(chapter_num),
									url: Some(format!("{BASE_URL}{chapter_href}")),
									..Default::default()
								});
							}
						}
					} else if let Some(items) = volume.select(".chapter-li-a") {
						for item in items {
							let chapter_href = item.attr("href").unwrap_or_default();
							let Some(chapter_key) = id_from_href(&chapter_href) else {
								continue;
							};
							let title = item
								.select_first("span")
								.and_then(|node| node.text())
								.unwrap_or_default();
							let chapter_num = extract_chapter_number(&title)
								.unwrap_or(chapters.len() as f32 + 1.0);
							chapters.push(Chapter {
								key: chapter_key,
								title: (!title.is_empty()).then_some(title),
								volume_number: volume_num,
								chapter_number: Some(chapter_num),
								url: Some(format!("{BASE_URL}{chapter_href}")),
								..Default::default()
							});
						}
					}
				}
			}
			chapters.reverse();
			manga.chapters = Some(chapters);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{BASE_URL}/read/{}/{}.html", manga.key, chapter.key);
		let html = gen_request(&url)?.html()?;
		let mut pages = Vec::new();
		if let Some(items) = html.select("#acontentz>img") {
			for item in items {
				if let Some(src) = item.attr("data-src") {
					let url = src.trim().to_string();
					if !url.is_empty() {
						pages.push(Page {
							content: PageContent::url(url),
							..Default::default()
						});
					}
				}
			}
		}
		Ok(pages)
	}
}

impl ListingProvider for BiliComic {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let name = match listing.name.as_str() {
			"月点击榜" => "monthvisit",
			"周点击榜" => "weekvisit",
			"月推荐榜" => "monthvote",
			"周推荐榜" => "weekvote",
			"月鲜花榜" => "monthflower",
			"周鲜花榜" => "weekflower",
			"月鸡蛋榜" => "monthegg",
			"周鸡蛋榜" => "weekegg",
			"最近更新" => "lastupdate",
			"最新入库" => "postdate",
			"收藏榜" => "goodnum",
			"新书榜" => "newhot",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{BASE_URL}/top/{name}/1.html");
		let html = gen_request(&url)?.html()?;
		let entries = parse_book_list(&html);
		Ok(MangaPageResult {
			entries,
			has_next_page: false,
		})
	}
}

impl ImageRequestProvider for BiliComic {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?
			.header("User-Agent", UA)
			.header("Referer", BASE_URL))
	}
}

register_source!(BiliComic, ListingProvider, ImageRequestProvider);
