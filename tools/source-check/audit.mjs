import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { createHost, curlRequest } from "./host.mjs";
import { buildDefaultFiltersV7, createHostV7, isV7Wasm } from "./host-v7.mjs";

const id = process.argv[2];
if (!id?.startsWith("zh.")) {
  throw new Error("Usage: node tools/source-check/audit.mjs zh.source [path/to/plugin.wasm]");
}
const rawIndex = JSON.parse(readFileSync("public/index.min.json", "utf8"));
const index = Array.isArray(rawIndex) ? rawIndex : (rawIndex.sources ?? []);
const directory = [`src/rust/${id}`, `src/as/${id}`].find((path) => existsSync(`${path}/res/source.json`));
const metadata = directory ? JSON.parse(readFileSync(`${directory}/res/source.json`, "utf8")) : null;
const entry = index.find((source) => source.id === (metadata?.info.id ?? id));
const filterConfig =
  directory && existsSync(`${directory}/res/filters.json`)
    ? JSON.parse(readFileSync(`${directory}/res/filters.json`, "utf8"))
    : [];
const defaults = {};
if (directory && existsSync(`${directory}/res/settings.json`)) {
  const settings = JSON.parse(readFileSync(`${directory}/res/settings.json`, "utf8"));
  for (const setting of settings.flatMap((group) => group.items ?? [group])) {
    if (setting.key && setting.default !== undefined) {
      defaults[setting.key] = setting.default;
    }
  }
}
let wasm;
if (process.argv[3]) {
  wasm = readFileSync(process.argv[3]);
} else {
  if (!entry) {
    throw new Error("Deprecated/unpublished source: build it and supply its WASM path explicitly");
  }
  const packagePath = entry.downloadURL ? `public/${entry.downloadURL}` : `public/sources/${entry.file}`;
  const result = spawnSync(
    "python3",
    [
      "-c",
      'import sys,zipfile;sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("Payload/main.wasm"))',
      packagePath,
    ],
    { maxBuffer: 10 * 1024 * 1024 },
  );
  if (result.status !== 0) {
    throw new Error(result.stderr.toString());
  }
  wasm = result.stdout;
}
const v7 = isV7Wasm(wasm);
const report = {
  source: id,
  version: process.argv[3] ? metadata?.info.version : entry?.version,
  abi: v7 ? "0.7" : "0.6",
  checkedAt: new Date().toISOString(),
  checks: {},
};
let host;
try {
  if (v7) {
    host = createHostV7(wasm, { defaults });
    const filters = buildDefaultFiltersV7(filterConfig);
    const list = host.getSearchMangaList(null, 1, filters);
    if (!list?.entries?.length) {
      throw new Error("Empty manga list");
    }
    report.checks.list = { count: list.entries.length };
    const sample = list.entries[0];
    const search = host.getSearchMangaList(sample.title, 1, filters);
    if (!search?.entries?.length) {
      throw new Error("Empty search result");
    }
    report.checks.search = { count: search.entries.length };
    const manga = host.getMangaUpdate(sample, true, true);
    if (!manga?.title || !manga.key) {
      throw new Error("Missing manga details");
    }
    report.checks.details = { id: manga.key, hasCover: Boolean(manga.cover) };
    const chapters = manga.chapters ?? [];
    if (!chapters.length) {
      throw new Error("Empty chapter list");
    }
    report.checks.chapters = { count: chapters.length };
    const pages = host.getPageList(manga, chapters.at(-1));
    if (!pages?.length || !pages.every((page) => page.url || page.text)) {
      throw new Error("Empty or incomplete page list");
    }
    report.checks.pages = { count: pages.length };
    if (pages[0].url) {
      const response = curlRequest(host.getImageRequest(pages[0].url, pages[0].context), { imageProbe: true });
      const signature = response.body.subarray(0, 16).toString("hex");
      const avif =
        response.body.subarray(4, 8).toString() === "ftyp" && /avif|avis/.test(response.body.subarray(8, 40).toString());
      const image =
        /^(ffd8ff|89504e470d0a1a0a|47494638)/.test(signature) ||
        (signature.startsWith("52494646") && response.body.subarray(8, 12).toString() === "WEBP") ||
        avif;
      if (![200, 206].includes(response.status) || !image) {
        throw new Error(`Image probe did not return recognized image bytes (HTTP ${response.status})`);
      }
      report.checks.image = { status: response.status, contentType: response.headers["content-type"], signature };
    } else {
      report.checks.image = { embeddedText: true };
    }
  } else {
    // Aidoku 0.6 遗留图源兼容路径。
    const filters = filterConfig.flatMap((filter) => {
      if (filter.type === "select") {
        return [{ name: filter.name, type: 4, value: filter.default ?? 0 }];
      }
      if (filter.type === "sort") {
        return [{ name: filter.name, type: 5, value: filter.default ?? { index: 0, ascending: false } }];
      }
      return [];
    });
    host = createHost(wasm, { defaults });
    const list = host.call("get_manga_list", filters);
    if (!list?.manga?.length) {
      throw new Error("Empty manga list");
    }
    report.checks.list = { count: list.manga.length };
    const sample = list.manga[0];
    const search = host.call("get_manga_list", [...filters, { name: "标题", type: 7, value: sample.title }]);
    if (!search?.manga?.length) {
      throw new Error("Empty search result");
    }
    report.checks.search = { count: search.manga.length };
    const manga = host.call("get_manga_details", sample);
    if (!manga?.title || !manga.id) {
      throw new Error("Missing manga details");
    }
    report.checks.details = { id: manga.id, hasCover: Boolean(manga.cover) };
    const chapters = host.call("get_chapter_list", manga);
    if (!chapters?.length) {
      throw new Error("Empty chapter list");
    }
    report.checks.chapters = { count: chapters.length };
    const pages = host.call("get_page_list", { ...chapters.at(-1), mangaId: manga.id });
    if (!pages?.length || !pages.every((page) => page.url || page.base64)) {
      throw new Error("Empty or incomplete page list");
    }
    report.checks.pages = { count: pages.length };
    if (pages[0].url) {
      const response = curlRequest(host.imageRequest(pages[0].url), { imageProbe: true });
      const signature = response.body.subarray(0, 16).toString("hex");
      const avif =
        response.body.subarray(4, 8).toString() === "ftyp" && /avif|avis/.test(response.body.subarray(8, 40).toString());
      const image =
        /^(ffd8ff|89504e470d0a1a0a|47494638)/.test(signature) ||
        (signature.startsWith("52494646") && response.body.subarray(8, 12).toString() === "WEBP") ||
        avif;
      if (![200, 206].includes(response.status) || !image) {
        throw new Error(`Image probe did not return recognized image bytes (HTTP ${response.status})`);
      }
      report.checks.image = { status: response.status, contentType: response.headers["content-type"], signature };
    } else {
      report.checks.image = { embeddedBase64: true };
    }
  }
  report.result = "PASS";
} catch (error) {
  report.result = "FAILED";
  report.error = error.message;
  process.exitCode = 1;
}
report.requests = host?.requests ?? [];
console.log(JSON.stringify(report, null, 2));
