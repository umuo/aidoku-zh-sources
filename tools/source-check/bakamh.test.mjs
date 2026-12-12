import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { createHostV7 } from "./host-v7.mjs";

const result = spawnSync("python3", [
  "-c",
  'import sys,zipfile;sys.stdout.buffer.write(zipfile.ZipFile("public/sources/zh.bakamh-v4.aix").read("Payload/main.wasm"))',
]);
assert.equal(result.status, 0);

function hostFor(html) {
  return createHostV7(result.stdout, {
    transport(request) {
      return { status: 200, url: request.url, headers: { "content-type": "text/html" }, body: Buffer.from(html) };
    },
  });
}

test("巴卡漫画从 meta content 获取标题，而不是读取空文本", () => {
  const host = hostFor(
    '<meta property="og:title" content="Sample"><meta property="og:image" content="https://images.example/cover.png"><div class="post-content"><div></div><div><div class="summary-content">OnGoing</div></div><div></div><div><div><p>Summary</p></div></div></div>',
  );
  assert.equal(host.getMangaUpdate({ key: "sample" }, true, false).title, "Sample");
});

test("巴卡漫画兼容站点的新旧章节类名，不丢失顺序或重复章节", () => {
  for (const classes of ["mkjp-chapter", "wp-manga-chapter", "mkjp-chapter wp-manga-chapter"]) {
    const host = hostFor(
      `<ul><li class="${classes}"><a href="https://bakamh.com/manga/sample/c-2/">Chapter 2</a></li><li class="${classes}"><a href="https://bakamh.com/manga/sample/c-1/">Chapter 1</a></li></ul>`,
    );
    const chapters = host.getMangaUpdate({ key: "sample" }, false, true).chapters ?? [];
    assert.deepEqual(
      chapters.map(({ key, chapter_number }) => ({ key, chapter_number })),
      [
        { key: "c-2", chapter_number: 2 },
        { key: "c-1", chapter_number: 1 },
      ],
    );
  }
});

test("巴卡漫画默认列表 URL 不含双斜杠路径，空章节返回错误", () => {
  const host = hostFor("");
  host.getSearchMangaList(null, 1, []);
  assert.equal(host.requests[0].url, "https://bakamh.com/page/1/");
  assert.throws(() => host.getMangaUpdate({ key: "sample" }, false, true));
});
