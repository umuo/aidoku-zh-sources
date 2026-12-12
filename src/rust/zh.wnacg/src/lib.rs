#![no_std]

use aidoku::{
	Chapter, ContentRating, FilterValue, ImageRequestProvider, Listing, ListingProvider, Manga,
	MangaPageResult, MangaStatus, Page, PageContent, PageContext, Result, Source, Viewer,
	alloc::{String, Vec, string::ToString, vec},
	helpers::uri::encode_uri,
	imports::net::Request,
	prelude::*,
};

const WWW_URL: &str = "https://www.wnacg.buzz";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

const FILTER_CATEGORY_5: [&str; 4] = ["5", "1", "12", "16"];
const FILTER_CATEGORY_6: [&str; 4] = ["6", "9", "13", "17"];
const FILTER_CATEGORY_7: [&str; 4] = ["7", "10", "14", "18"];

fn gen_request(url: &str) -> Result<Request> {
	Ok(Request::get(url)?.header("User-Agent", UA))
}

fn parse_gallery_list(html: &aidoku::imports::html::Document) -> Vec<Manga> {
	let mut entries = Vec::new();
	if let Some(items) = html.select(".gallary_item") {
		for item in items {
			let href = item
				.select_first(".pic_box>a")
				.and_then(|node| node.attr("href"))
				.unwrap_or_default();
			let Some(key) = href
				.split('-')
				.next_back()
				.map(|s| s.replace(".html", ""))
				.filter(|s| !s.is_empty())
			else {
				continue;
			};
			let cover = item
				.select_first(".pic_box>a>img")
				.and_then(|node| node.attr("src"))
				.filter(|s| !s.is_empty())
				.map(|src| {
					if src.starts_with("http://") || src.starts_with("https://") {
						src
					} else {
						format!("https:{src}")
					}
				});
			let title = item
				.select_first(".info>.title>a")
				.and_then(|node| node.text())
				.map(|text| text.trim().to_string())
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

struct Wnacg;

impl Source for Wnacg {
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
		let mut category = String::new();
		let mut lang_idx: usize = 0;

		for filter in filters {
			if let FilterValue::Select { id, value } = filter {
				match id.as_str() {
					"category" => {
						category = value;
					}
					"lang" => {
						lang_idx = value.parse::<usize>().unwrap_or(0);
					}
					_ => continue,
				}
			}
		}

		let resolved_category = match category.as_str() {
			"5" => FILTER_CATEGORY_5.get(lang_idx).copied().unwrap_or("5"),
			"6" => FILTER_CATEGORY_6.get(lang_idx).copied().unwrap_or("6"),
			"7" => FILTER_CATEGORY_7.get(lang_idx).copied().unwrap_or("7"),
			other => other,
		};

		let url = if query.is_empty() {
			format!("{WWW_URL}/albums-index-page-{page}-cate-{resolved_category}.html")
		} else {
			format!(
				"{WWW_URL}/search/index.php?q={}&s=create_time_DESC&syn=yes&p={page}",
				encode_uri(query.as_str())
			)
		};
		let html = gen_request(&url)?.html()?;
		let entries = parse_gallery_list(&html);
		Ok(MangaPageResult {
			entries,
			has_next_page: true,
		})
	}

	fn get_manga_update(
		&self,
		mut manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		let id = manga.key.clone();
		let url = format!("{WWW_URL}/photos-index-aid-{id}.html");

		if needs_details {
			let html = gen_request(&url)?.html()?;
			let raw_cover = html
				.select_first("#bodywrap>div>.uwthumb>img")
				.and_then(|node| node.attr("src"))
				.unwrap_or_default();
			let cover = if raw_cover.is_empty() {
				None
			} else if raw_cover.starts_with("http://") || raw_cover.starts_with("https://") {
				Some(raw_cover)
			} else {
				Some(format!("https://{}", raw_cover.trim_start_matches('/')))
			};
			if let Some(title) = html
				.select_first("#bodywrap>h2")
				.and_then(|node| node.text())
				.filter(|s| !s.is_empty())
			{
				manga.title = title;
			}
			let mut tags: Vec<String> = html
				.select_first("#bodywrap>div>.uwconn>label:nth-child(1)")
				.and_then(|node| node.text())
				.map(|text| {
					text.replace("分類：", "")
						.split('／')
						.flat_map(|part| part.split('&'))
						.map(|part| part.trim().to_string())
						.filter(|part| !part.is_empty())
						.collect()
				})
				.unwrap_or_default();
			if let Some(tag_nodes) = html.select("#bodywrap>div>.uwconn>.addtags>.tagshow") {
				for node in tag_nodes {
					if let Some(tag) = node
						.text()
						.map(|t| t.trim().to_string())
						.filter(|t| !t.is_empty())
					{
						tags.push(tag);
					}
				}
			}
			manga.cover = cover;
			manga.url = Some(url.clone());
			manga.tags = (!tags.is_empty()).then_some(tags);
			manga.status = MangaStatus::Unknown;
			manga.content_rating = ContentRating::NSFW;
			manga.viewer = Viewer::RightToLeft;
		}

		if needs_chapters {
			manga.chapters = Some(vec![Chapter {
				key: id,
				title: Some(String::from("第 1 话")),
				chapter_number: Some(1.0),
				url: Some(url),
				..Default::default()
			}]);
		}

		Ok(manga)
	}

	fn get_page_list(&self, manga: Manga, _chapter: Chapter) -> Result<Vec<Page>> {
		let url = format!("{WWW_URL}/photos-gallery-aid-{}.html", manga.key);
		let text = gen_request(&url)?.string()?;
		let mut pages = Vec::new();
		for item in text.split("\\\"").filter(|part| part.starts_with("//")) {
			pages.push(Page {
				content: PageContent::url(format!("https:{item}")),
				..Default::default()
			});
		}
		Ok(pages)
	}
}

impl ListingProvider for Wnacg {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		let category = match listing.name.as_str() {
			"CG画集" => "2",
			"3D漫画" => "22",
			"Cosplay" => "3",
			"韩漫" => "19",
			_ => return self.get_search_manga_list(None, page, Vec::new()),
		};
		let url = format!("{WWW_URL}/albums-index-page-{page}-cate-{category}.html");
		let html = gen_request(&url)?.html()?;
		let entries = parse_gallery_list(&html);
		Ok(MangaPageResult {
			entries,
			has_next_page: true,
		})
	}
}

impl ImageRequestProvider for Wnacg {
	fn get_image_request(&self, url: String, _context: Option<PageContext>) -> Result<Request> {
		Ok(Request::get(url)?.header("Referer", WWW_URL))
	}
}

register_source!(Wnacg, ListingProvider, ImageRequestProvider);
