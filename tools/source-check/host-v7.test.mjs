import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { createHostV7 } from "./host-v7.mjs";

function readWasm(aixPath) {
  const result = spawnSync("python3", [
    "-c",
    'import sys,zipfile;sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("Payload/main.wasm"))',
    aixPath,
  ]);
  assert.equal(result.status, 0);
  return result.stdout;
}

const wasm18mh = readWasm("public/sources/zh.18mh-v2.aix");
const documents18mh = {
  "/manga/page/1":
    '<div class="pb-2"><a href="/manga/sample"><div><img src="https://images.example/cover.png"><h3>Sample</h3></div></a></div>',
  "/manga/sample":
    '<title>Sample-18漫畫</title><meta property="og:image" content="https://images.example/cover.png"><div id="mangachapters" data-mid="5"></div>',
  "/manga/get":
    '<div id="allchapterlist"><div class="chapteritem"><a data-cs="101" href="manga/sample/first"><div><span>First chapter</span></div></a></div></div>',
  "/chapter/getcontent": '<div id="chapcontent"><div><img data-src="https://images.example/page.png"></div></div>',
};

test("Aidoku 0.7 宿主执行新版插件的 HTML 列表、详情、章节和图片解析", () => {
  const host = createHostV7(wasm18mh, {
    transport(request) {
      const url = new URL(request.url);
      assert.ok(documents18mh[url.pathname], `Unexpected URL: ${request.url}`);
      return {
        status: 200,
        url: request.url,
        headers: { "content-type": "text/html" },
        body: Buffer.from(documents18mh[url.pathname]),
      };
    },
  });
  const list = host.getSearchMangaList(null, 1, []);
  assert.equal(list.entries.length, 1);
  assert.equal(list.entries[0].key, "sample");
  const details = host.getMangaUpdate(list.entries[0], true, false);
  assert.equal(details.key, "sample/5");
  assert.equal(details.title, "Sample");
  const updated = host.getMangaUpdate(details, false, true);
  assert.equal(updated.chapters[0].key, "101");
  const pages = host.getPageList(details, updated.chapters[0]);
  assert.equal(pages[0].url, "https://images.example/page.png");
  assert.equal(host.requests.length, 4);
});

test("Aidoku 0.7 宿主保留 HTTP 失败状态与 Cloudflare 标记", () => {
  const host = createHostV7(wasm18mh, {
    transport(request) {
      return {
        status: 403,
        url: request.url,
        headers: { "cf-mitigated": "challenge" },
        body: Buffer.from("challenge"),
      };
    },
  });
  assert.equal(host.getSearchMangaList(null, 1, []).entries.length, 0);
  assert.equal(host.requests[0].status, 403);
  assert.equal(host.requests[0].challenge, "challenge");
});

test("Aidoku 0.7 宿主按页面声明识别 Big5 编码", () => {
  const body = Buffer.concat([
    Buffer.from('<meta charset="big5"><div class="pb-2"><a href="/manga/sample"><div><img src="cover.png"><h3>'),
    Buffer.from("a4a4a4e5", "hex"),
    Buffer.from("</h3></div></a></div>"),
  ]);
  const host = createHostV7(wasm18mh, {
    transport(request) {
      return { status: 200, url: request.url, headers: { "content-type": "text/html" }, body };
    },
  });
  assert.equal(host.getSearchMangaList(null, 1, []).entries[0].title, "中文");
});

test("Aidoku 0.7 哔咔漫画插件生成秒级签名时间与 HMAC 签名，测试不发起登录", () => {
  const wasm = readWasm("public/sources/zh.manhuabika-v2.aix");
  const now = Math.floor(Date.now() / 1000);
  const host = createHostV7(wasm, {
    defaults: { token: "fixture-token" },
    transport(request) {
      assert.equal(request.method, "GET");
      assert.equal(new URL(request.url).pathname, "/comics");
      assert.ok(Math.abs(Number(request.headers.time) - now) < 5);
      assert.match(request.headers.signature, /^[a-f0-9]{64}$/);
      return {
        status: 200,
        url: request.url,
        headers: { "content-type": "application/json" },
        body: Buffer.from(JSON.stringify({ data: { comics: { docs: [], page: 1, pages: 1 } } })),
      };
    },
  });
  assert.equal(host.getSearchMangaList(null, 1, []).entries.length, 0);
  assert.equal(host.requests.length, 1);
});

test("Aidoku 0.7 漫画人插件隐藏报告中的账号和签名参数，真实请求保持原值", () => {
  const wasm = readWasm("public/sources/zh.manhuaren-v3.aix");
  const host = createHostV7(wasm, {
    defaults: { uid: "fixture-user", token: "fixture-token" },
    transport(request) {
      assert.equal(new URL(request.url).searchParams.get("gui"), "fixture-user");
      return { status: 200, url: request.url, headers: {}, body: Buffer.from('{"response":{"mangas":[]}}') };
    },
  });
  host.getSearchMangaList(null, 1, []);
  const url = new URL(host.requests[0].url);
  assert.equal(url.searchParams.get("gui"), "[redacted]");
  assert.equal(url.searchParams.get("gsn"), "[redacted]");
  assert.ok(!host.requests[0].url.includes("fixture-user"));
});

test("Aidoku 0.7 Komiic 与 NoyAcg 插件正确处理 GraphQL / 会话及图片 Referer", () => {
  const komiic = createHostV7(readWasm("public/sources/zh.komiic-v4.aix"), {
    defaults: { cookie: "k=v" },
    transport(request) {
      assert.equal(request.method, "POST");
      assert.equal(request.headers.Cookie, "k=v");
      return {
        status: 200,
        url: request.url,
        headers: { "content-type": "application/json" },
        body: Buffer.from(
          JSON.stringify({
            data: {
              recentUpdate: [
                { id: "42", title: "Sample", status: "ONGOING", imageUrl: "https://komiic.com/cover.jpg", authors: [], categories: [] },
              ],
            },
          }),
        ),
      };
    },
  });
  const listing = komiic.getMangaList({ id: "recent", name: "最近更新" }, 1);
  assert.equal(listing.entries[0].key, "42");
  const imgReq = komiic.getImageRequest("https://komiic.com/api/image/abc?mangaId=42&chapterId=99");
  assert.equal(imgReq.headers.Referer, "https://komiic.com/comic/42/chapter/99/images/all");
  assert.equal(imgReq.headers.Cookie, "k=v");

  const noy = createHostV7(readWasm("public/sources/zh.noy1-v4.aix"), {
    defaults: { session: "fixture-session" },
    transport(request) {
      assert.equal(request.headers.Cookie, "NOY_SESSION=fixture-session");
      return {
        status: 200,
        url: request.url,
        headers: { "content-type": "application/json" },
        body: Buffer.from(JSON.stringify({ info: [{ Bid: 7, Bookname: "Book", Author: "A", Ptag: "tag1" }], len: 1 })),
      };
    },
  });
  const noyList = noy.getSearchMangaList(null, 1, []);
  assert.equal(noyList.entries[0].key, "7");
  assert.equal(noy.getMangaUpdate({ key: "7" }, false, true).chapters[0].key, "7");
  assert.equal(noy.getImageRequest("https://img.noy.asia/7/1.webp").headers.Referer, "https://noy1.top");
});
