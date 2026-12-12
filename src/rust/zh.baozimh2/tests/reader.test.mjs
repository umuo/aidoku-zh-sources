import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createHostV7 } from "../../../../tools/source-check/host-v7.mjs";

// 使用实际 Aidoku 0.7 WASM 导出和模拟宿主验证阅读流程，不访问网络。
const wasm = readFileSync(
  process.env.BAOZIMH2_WASM_PATH ??
    new URL("../../../../target/wasm32-unknown-unknown/release/aidoku_baozimh2.wasm", import.meta.url),
);
// 固定编码样本已与站点 chapter-decoder.js 的输出交叉核对。
const fixtures = JSON.parse(readFileSync(new URL("fixtures/images.json", import.meta.url), "utf8"));

function reader(responseData, mid = "5") {
  const host = createHostV7(wasm, {
    transport(request) {
      if (request.url.startsWith("https://baozimh.org/manga/")) {
        return {
          status: 200,
          url: request.url,
          headers: { "content-type": "text/html" },
          body: Buffer.from(`<div id="mangachapters" data-mid="${mid}"></div>`),
        };
      }
      const data = typeof responseData === "function" ? responseData(request) : responseData;
      return {
        status: 200,
        url: request.url,
        headers: { "content-type": "application/json" },
        body: Buffer.from(JSON.stringify(data)),
      };
    },
  });
  return {
    requests: host.requests,
    pages(mangaKey = "example/5") {
      return host.getPageList({ key: mangaKey }, { key: "1758522" });
    },
    chapters(mangaKey = "example/5") {
      return host.getMangaUpdate({ key: mangaKey }, false, true).chapters ?? [];
    },
    imageRequest(url = "https://c-nd3-1.6wm.top/first.webp") {
      return host.getImageRequest(url);
    },
  };
}

function response(images, line = 1) {
  return { status: true, data: { info: { images: { images, line } } } };
}

test("新版编码图片列表按原顺序生成阅读页，并按线路选择图片域名", () => {
  for (const fixture of fixtures.filter((item) => item.images.length > 0)) {
    for (const line of [1, 2, 3]) {
      const source = reader(response(fixture.encoded, line));
      const host = line === 2 ? "https://c-nd2-1.6wm.top" : "https://c-nd3-1.6wm.top";
      assert.deepEqual(
        source.pages().map((page) => page.url),
        fixture.images.map((image) => host + image.url),
      );
      assert.equal(source.requests[0].url, "https://v2.apikk.top/api/v2/chapter/getinfo?m=5&c=1758522");
      assert.deepEqual(source.requests[0].headers, { Origin: "https://baozimh.org", Referer: "https://baozimh.org" });
    }
  }
});

test("兼容明文列表、缺省线路、绝对地址和没有前导斜杠的图片路径", () => {
  const data = response([
    { url: "/first.webp" },
    { url: "second.webp" },
    { url: "https://images.example/third.webp" },
    { url: "//images.example/fourth.webp" },
  ]);
  delete data.data.info.images.line;
  const source = reader(data);
  assert.deepEqual(
    source.pages().map((page) => page.url),
    [
      "https://c-nd3-1.6wm.top/first.webp",
      "https://c-nd3-1.6wm.top/second.webp",
      "https://images.example/third.webp",
      "https://images.example/fourth.webp",
    ],
  );
});

test("截断、非法字符、空列表和错误响应应返回错误，不能使插件崩溃", () => {
  const encoded = fixtures[0].encoded;
  const invalid = ["", "J7rnQ", "J7rkDW4snQ", "J7r中文kDW4snQ", "not-encoded", "J7r??kD??W4s??nQ"];
  for (let length = 1; length < encoded.length; length++) {
    invalid.push(encoded.slice(0, length));
  }
  for (const value of [...invalid, [], fixtures.at(-1).encoded, null, {}]) {
    assert.throws(() => reader(response(value)).pages());
  }
  assert.throws(() => reader({ status: false }).pages());
  assert.throws(() => reader(response([{ url: null }])).pages());
  assert.throws(() => reader(response([{ url: "" }])).pages());
  assert.throws(() => reader(response([{ url: "/first.webp" }, null])).pages());
});

test("旧书架条目缺少数字 ID 时，从详情补齐后请求章节图片", () => {
  const source = reader(response([{ url: "/first.webp" }]));
  assert.equal(source.pages("example").length, 1);
  assert.deepEqual(
    source.requests.map((request) => request.url),
    ["https://baozimh.org/manga/example", "https://v2.apikk.top/api/v2/chapter/getinfo?m=5&c=1758522"],
  );
  for (const mid of ["", "invalid"]) {
    assert.throws(() => reader(response([]), mid).pages("example"));
  }
});

test("章节列表使用新 API，保留章节 ID、标题、顺序和网页链接", () => {
  const source = reader({
    data: {
      chapters: [
        { id: 101, attributes: { title: "第一话", slug: "chapter-1" } },
        { id: 102, attributes: { title: "第二话", slug: "chapter-2" } },
      ],
    },
  });
  assert.deepEqual(
    source.chapters().map(({ key, title, chapter_number, url }) => ({ key, title, chapter_number, url })),
    [
      { key: "102", title: "第二话", chapter_number: 2, url: "https://baozimh.org/manga/example/chapter-2" },
      { key: "101", title: "第一话", chapter_number: 1, url: "https://baozimh.org/manga/example/chapter-1" },
    ],
  );
  assert.equal(source.requests[0].url, "https://v2.apikk.top/api/v2/manga/get?mid=5&mode=all");
});

test("图片下载保留站点 Referer", () => {
  assert.equal(reader(response([])).imageRequest().headers.Referer, "https://baozimh.org");
});

test("目录必须获取全部章节，不能使用只返回首尾共40章的旧接口", () => {
  const list = Array.from({ length: 85 }, (_, index) => ({
    id: index + 101,
    attributes: { title: `第${index + 1}话`, slug: `chapter-${index + 1}` },
  }));
  const source = reader((request) => ({
    data: {
      chapters:
        request.url === "https://v2.apikk.top/api/v2/manga/get?mid=5&mode=all"
          ? list
          : [...list.slice(0, 20), ...list.slice(-20)],
    },
  }));
  const chapters = source.chapters();
  assert.equal(source.requests[0].url, "https://v2.apikk.top/api/v2/manga/get?mid=5&mode=all");
  assert.equal(chapters.length, 85);
  assert.deepEqual(
    chapters.map((chapter) => chapter.key),
    list.map((chapter) => String(chapter.id)).reverse(),
  );
  assert.equal(chapters.find((chapter) => chapter.key === "143").title, "第43话");
});
