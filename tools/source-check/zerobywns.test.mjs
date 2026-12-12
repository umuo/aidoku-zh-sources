import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { createHostV7 } from "./host-v7.mjs";

const archive = spawnSync("python3", [
  "-c",
  'import sys,zipfile;sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("Payload/main.wasm"))',
  process.env.ZERO_AIX_PATH ?? "public/sources/zh.zerobywns-v12.aix",
]);
assert.equal(archive.status, 0);
function hostFor(body, url = "http://www.zerobywav.com", cookie = "") {
  const host = createHostV7(archive.stdout, {
    defaults: { url, cookie, username: "", password: "" },
    transport(request) {
      return { status: 200, url: request.url, headers: {}, body: Buffer.from(body) };
    },
  });
  return host;
}
test("zero 新列表和详情读取正确字段，旧默认域名自动迁移", () => {
  const host = hostFor(
    '<div class="col-50"><a href="/Android2/details/?kuid=23185"><div><img src="http://example.org/cover.jpg"></div><div class="image-title">Sample</div></a></div>',
  );
  const list = host.getSearchMangaList(null, 1, []);
  assert.equal(list.entries[0].key, "23185");
  assert.equal(list.entries[0].title, "Sample");
  assert.equal(new URL(host.requests[0].url).hostname, "www.zerobyw33.com");
  const detail = hostFor(
    '<div class="col-33"><img src="http://example.org/cover.jpg"></div><div class="col-66"><h3>Sample</h3><p class="shuxinglabel"><span>作者:Alice</span><a href="?category_id=1">Genre</a><span>已完结</span></p></div><div class="summary">Synopsis</div>',
  ).getMangaUpdate({ key: "23185" }, true, false);
  assert.equal(detail.key, "23185");
  assert.equal(detail.title, "Sample");
  assert.deepEqual(detail.authors, ["Alice"]);
  assert.equal(detail.description, "Synopsis");
});
test("zero 保留用户自定义地址和旧布局，兼容新目录", () => {
  const host = hostFor(
    '<div class="uk-card"><div><a href="?kuid=23185"><img src="http://example.org/cover.jpg"></a></div><div><p><a>Old</a></p></div></div>',
    "https://custom.example",
  );
  assert.equal(host.getSearchMangaList(null, 1, []).entries[0].title, "Old");
  assert.equal(new URL(host.requests[0].url).hostname, "custom.example");
  const chapters =
    hostFor(
      '<div class="zjlist"><a href="/Android2/view/?zjid=10">1</a><a href="/Android2/view/?zjid=20">2</a></div>',
    ).getMangaUpdate({ key: "23185" }, false, true).chapters ?? [];
  assert.deepEqual(
    chapters.map((c) => c.key),
    ["20", "10"],
  );
});
test("zero 新旧图片格式、转义和顺序均有效，不执行 JS", () => {
  for (const body of [
    '<script>window.imagelist=[];window.imagelist.push("http://example.org/1.jpg");window.imagelist.push("https:\\/\\/example.org/2.jpg");</script>',
    '<script>var zjinfoimages = [];zjinfoimages.push("http://example.org/1.jpg");zjinfoimages.push("https:\\/\\/example.org/2.jpg");</script>',
    '<script>let listimg=[{"file":"http://example.org/1.jpg"},{"file":"https://example.org/2.jpg"}];</script>',
  ]) {
    const pages = hostFor(body).getPageList({ key: "23185" }, { key: "10" });
    assert.deepEqual(
      pages.map((page) => page.url),
      ["http://example.org/1.jpg", "https://example.org/2.jpg"],
    );
  }
  for (const body of [
    "",
    "<script>window.imagelist.push(runCode());</script>",
    '<script>window.imagelist.push("https://example.org/1.jpg", "https://example.org/2.jpg");</script>',
    '<script>window.imagelist.push("javascript:alert(1)");</script>',
  ]) {
    assert.throws(() => hostFor(body).getPageList({ key: "23185" }, { key: "10" }));
  }
});

test("zero 图片请求设置规范 Referer 且不覆写客户端 Cookie", () => {
  const body = '<script>window.imagelist.push("http://tupa.zerobyw33.com/manhua/test/1/001.jpg");</script>';
  const host = hostFor(body);
  const [page] = host.getPageList({ key: "23185" }, { key: "10" });
  const image = host.getImageRequest(page.url);
  assert.equal(image.url, page.url);
  assert.equal(image.headers.Referer, "http://www.zerobyw33.com/");
  assert.equal("Cookie" in image.headers, false);
});

test("zero 图片请求保留自定义站点，去除重复斜线且不注入空 Cookie", () => {
  for (const url of ["https://custom.example/base", "https://custom.example/base/"]) {
    const request = hostFor("", url).getImageRequest("https://images.example/page.jpg");
    assert.equal(request.headers.Referer, "https://custom.example/base/");
    assert.equal("Cookie" in request.headers, false);
  }
});
