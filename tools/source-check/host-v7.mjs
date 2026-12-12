import { load } from "cheerio";
import { curlRequest } from "./host.mjs";

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export class PostcardWriter {
  constructor() {
    this.chunks = [];
  }

  u8(value) {
    this.chunks.push(value & 0xff);
  }

  bytes(buffer) {
    for (const byte of buffer) {
      this.chunks.push(byte);
    }
  }

  bool(value) {
    this.u8(value ? 1 : 0);
  }

  uvarint(value) {
    let n = BigInt(value);
    if (n < 0n) {
      throw new Error(`Negative uvarint: ${value}`);
    }
    while (n >= 0x80n) {
      this.u8(Number((n & 0x7fn) | 0x80n));
      n >>= 7n;
    }
    this.u8(Number(n));
  }

  i32(value) {
    const n = BigInt(Math.trunc(value));
    const zz = (n << 1n) ^ (n >> 31n);
    this.uvarint(zz & 0xffffffffn);
  }

  i64(value) {
    const n = BigInt(Math.trunc(value));
    const zz = (n << 1n) ^ (n >> 63n);
    this.uvarint(zz & 0xffffffffffffffffn);
  }

  f32(value) {
    const buf = new ArrayBuffer(4);
    new DataView(buf).setFloat32(0, value, true);
    this.bytes(new Uint8Array(buf));
  }

  str(value) {
    const encoded = encoder.encode(value ?? "");
    this.uvarint(encoded.length);
    this.bytes(encoded);
  }

  opt(value, writeFn) {
    if (value === null || value === undefined) {
      this.u8(0);
      return;
    }
    this.u8(1);
    writeFn(value);
  }

  vec(items, writeFn) {
    const list = items ?? [];
    this.uvarint(list.length);
    for (const item of list) {
      writeFn(item);
    }
  }

  map(record, writeKey, writeValue) {
    const entries = Object.entries(record ?? {});
    this.uvarint(entries.length);
    for (const [k, v] of entries) {
      writeKey(k);
      writeValue(v);
    }
  }

  finish() {
    return new Uint8Array(this.chunks);
  }
}

export class PostcardReader {
  constructor(bytes) {
    this.bytes = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
    this.offset = 0;
  }

  u8() {
    if (this.offset >= this.bytes.length) {
      throw new Error("Unexpected EOF in postcard stream");
    }
    return this.bytes[this.offset++];
  }

  bool() {
    return this.u8() !== 0;
  }

  uvarint() {
    let result = 0n;
    let shift = 0n;
    while (true) {
      const byte = BigInt(this.u8());
      result |= (byte & 0x7fn) << shift;
      if ((byte & 0x80n) === 0n) {
        return result;
      }
      shift += 7n;
    }
  }

  u32() {
    return Number(this.uvarint());
  }

  i32() {
    const zz = this.uvarint();
    const signed = (zz >> 1n) ^ -(zz & 1n);
    return Number(signed);
  }

  i64() {
    const zz = this.uvarint();
    const signed = (zz >> 1n) ^ -(zz & 1n);
    return Number(signed);
  }

  f32() {
    const view = new DataView(this.bytes.buffer, this.bytes.byteOffset + this.offset, 4);
    this.offset += 4;
    return view.getFloat32(0, true);
  }

  str() {
    const len = this.u32();
    const slice = this.bytes.subarray(this.offset, this.offset + len);
    this.offset += len;
    return decoder.decode(slice);
  }

  opt(readFn) {
    const tag = this.u8();
    if (tag === 0) {
      return null;
    }
    return readFn();
  }

  vec(readFn) {
    const len = this.u32();
    const items = [];
    for (let i = 0; i < len; i += 1) {
      items.push(readFn());
    }
    return items;
  }

  map(readKey, readValue) {
    const len = this.u32();
    const result = {};
    for (let i = 0; i < len; i += 1) {
      const k = readKey();
      const v = readValue();
      result[k] = v;
    }
    return result;
  }
}

function encodeChapter(writer, chapter) {
  writer.str(chapter.key ?? chapter.id ?? "");
  writer.opt(chapter.title ?? null, (v) => writer.str(v));
  writer.opt(chapter.chapter_number ?? chapter.chapter ?? null, (v) => writer.f32(v));
  writer.opt(chapter.volume_number ?? chapter.volume ?? null, (v) => writer.f32(v));
  writer.opt(chapter.date_uploaded ?? null, (v) => writer.i64(v));
  writer.opt(chapter.scanlators ?? null, (list) => writer.vec(list, (s) => writer.str(s)));
  writer.opt(chapter.url ?? null, (v) => writer.str(v));
  writer.opt(chapter.language ?? null, (v) => writer.str(v));
  writer.opt(chapter.thumbnail ?? null, (v) => writer.str(v));
  writer.bool(Boolean(chapter.locked));
}

function decodeChapter(reader) {
  return {
    key: reader.str(),
    title: reader.opt(() => reader.str()),
    chapter_number: reader.opt(() => reader.f32()),
    volume_number: reader.opt(() => reader.f32()),
    date_uploaded: reader.opt(() => reader.i64()),
    scanlators: reader.opt(() => reader.vec(() => reader.str())),
    url: reader.opt(() => reader.str()),
    language: reader.opt(() => reader.str()),
    thumbnail: reader.opt(() => reader.str()),
    locked: reader.bool(),
  };
}

function encodeManga(writer, manga) {
  writer.str(manga.key ?? manga.id ?? "");
  writer.str(manga.title ?? "");
  writer.opt(manga.cover ?? null, (v) => writer.str(v));
  writer.opt(manga.artists ?? null, (list) => writer.vec(list, (s) => writer.str(s)));
  writer.opt(manga.authors ?? null, (list) => writer.vec(list, (s) => writer.str(s)));
  writer.opt(manga.description ?? null, (v) => writer.str(v));
  writer.opt(manga.url ?? null, (v) => writer.str(v));
  writer.opt(manga.tags ?? null, (list) => writer.vec(list, (s) => writer.str(s)));
  writer.uvarint(manga.status ?? 0);
  writer.uvarint(manga.content_rating ?? 0);
  writer.uvarint(manga.viewer ?? 0);
  writer.uvarint(manga.update_strategy ?? 0);
  writer.opt(manga.next_update_time ?? null, (v) => writer.i64(v));
  writer.opt(manga.chapters ?? null, (list) => writer.vec(list, (ch) => encodeChapter(writer, ch)));
}

function decodeManga(reader) {
  return {
    key: reader.str(),
    title: reader.str(),
    cover: reader.opt(() => reader.str()),
    artists: reader.opt(() => reader.vec(() => reader.str())),
    authors: reader.opt(() => reader.vec(() => reader.str())),
    description: reader.opt(() => reader.str()),
    url: reader.opt(() => reader.str()),
    tags: reader.opt(() => reader.vec(() => reader.str())),
    status: reader.u32(),
    content_rating: reader.u32(),
    viewer: reader.u32(),
    update_strategy: reader.u32(),
    next_update_time: reader.opt(() => reader.i64()),
    chapters: reader.opt(() => reader.vec(() => decodeChapter(reader))),
  };
}

function decodeMangaPageResult(reader) {
  return {
    entries: reader.vec(() => decodeManga(reader)),
    has_next_page: reader.bool(),
  };
}

function decodePage(reader) {
  const variant = reader.u32();
  let content;
  if (variant === 0) {
    const url = reader.str();
    const context = reader.opt(() => reader.map(() => reader.str(), () => reader.str()));
    content = { type: "url", url, context };
  } else if (variant === 1) {
    content = { type: "text", text: reader.str() };
  } else if (variant === 2) {
    content = { type: "image", ref: reader.i32() };
  } else if (variant === 3) {
    content = { type: "zip", url: reader.str(), path: reader.str() };
  } else {
    throw new Error(`Unknown PageContent variant: ${variant}`);
  }
  const thumbnail = reader.opt(() => reader.str());
  const has_description = reader.bool();
  const description = reader.opt(() => reader.str());
  return {
    content,
    url: content.type === "url" ? content.url : "",
    context: content.type === "url" ? content.context : null,
    thumbnail,
    has_description,
    description,
  };
}

function encodeListing(writer, listing) {
  writer.str(listing.id ?? listing.name ?? "");
  writer.str(listing.name ?? listing.id ?? "");
  writer.uvarint(listing.kind ?? 0);
}

function encodeFilterValue(writer, filter) {
  const kind = filter.type ?? filter.kind;
  if (kind === "text" || kind === 0) {
    writer.uvarint(0);
    writer.str(filter.id ?? "");
    writer.str(filter.value ?? "");
  } else if (kind === "sort" || kind === 1) {
    writer.uvarint(1);
    writer.str(filter.id ?? "");
    writer.i32(filter.index ?? 0);
    writer.bool(Boolean(filter.ascending));
  } else if (kind === "check" || kind === 2) {
    writer.uvarint(2);
    writer.str(filter.id ?? "");
    writer.i32(filter.value ?? 0);
  } else if (kind === "select" || kind === 3) {
    writer.uvarint(3);
    writer.str(filter.id ?? "");
    writer.str(filter.value ?? "");
  } else if (kind === "multi-select" || kind === "multiselect" || kind === 4) {
    writer.uvarint(4);
    writer.str(filter.id ?? "");
    writer.vec(filter.included ?? [], (s) => writer.str(s));
    writer.vec(filter.excluded ?? [], (s) => writer.str(s));
  } else if (kind === "range" || kind === 5) {
    writer.uvarint(5);
    writer.str(filter.id ?? "");
    writer.opt(filter.from ?? null, (v) => writer.f32(v));
    writer.opt(filter.to ?? null, (v) => writer.f32(v));
  } else {
    throw new Error(`Unsupported FilterValue kind: ${kind}`);
  }
}

function decodeDeepLinkResult(reader) {
  return reader.opt(() => {
    const manga_key = reader.opt(() => reader.str());
    const chapter_key = reader.opt(() => reader.str());
    const listing = reader.opt(() => ({
      id: reader.str(),
      name: reader.str(),
      kind: reader.u32(),
    }));
    return { manga_key, chapter_key, listing };
  });
}

function encodeDefaultValue(value) {
  const w = new PostcardWriter();
  if (typeof value === "boolean") {
    w.bool(value);
  } else if (typeof value === "number") {
    if (Number.isInteger(value)) {
      w.i32(value);
    } else {
      w.f32(value);
    }
  } else if (typeof value === "string") {
    w.str(value);
  } else if (Array.isArray(value)) {
    w.vec(value, (s) => w.str(String(s)));
  } else {
    return null;
  }
  return w.finish();
}

const HTTP_METHODS = ["GET", "POST", "PUT", "HEAD", "DELETE", "PATCH", "OPTIONS", "CONNECT", "TRACE"];

function parseSimpleDate(input, format) {
  const s = String(input ?? "").trim();
  if (!s) {
    return -5;
  }
  const m = s.match(/(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?:[ T](\d{1,2}):(\d{1,2})(?::(\d{1,2}))?)?/);
  if (m) {
    const year = Number(m[1]);
    const month = Number(m[2]) - 1;
    const day = Number(m[3]);
    const hour = Number(m[4] ?? 0);
    const min = Number(m[5] ?? 0);
    const sec = Number(m[6] ?? 0);
    return Math.floor(Date.UTC(year, month, day, hour, min, sec) / 1000);
  }
  const ts = Date.parse(s);
  if (!Number.isNaN(ts)) {
    return Math.floor(ts / 1000);
  }
  if (format && /^\d+$/.test(s)) {
    return Number(s);
  }
  return -5;
}

export function createHostV7(wasmBytes, { defaults = {}, transport = curlRequest, logs = [] } = {}) {
  const store = new Map();
  let nextId = 1;
  const settings = new Map(Object.entries(defaults));
  const requests = [];
  let memory = null;
  let exports = null;

  const put = (value) => {
    const id = nextId++;
    store.set(id, value);
    return id;
  };

  const readMemString = (ptr, len) => {
    if (ptr < 0 || len <= 0) {
      return "";
    }
    return decoder.decode(new Uint8Array(memory.buffer, ptr, len));
  };

  const readMemBytes = (ptr, len) => {
    if (ptr < 0 || len <= 0) {
      return new Uint8Array();
    }
    return new Uint8Array(memory.buffer, ptr, len).slice();
  };

  const wrapHtml = ($, nodes, baseUrl = "") => ({
    kind: "html",
    $,
    nodes,
    baseUrl,
  });

  const makeHtmlDoc = (htmlText, baseUrl = "") => {
    const $ = load(htmlText ?? "");
    return wrapHtml($, $.root(), baseUrl);
  };

  const resolveAbsAttr = (raw, baseUrl) => {
    if (!raw) {
      return "";
    }
    if (!baseUrl) {
      return raw;
    }
    try {
      return new URL(raw, baseUrl).toString();
    } catch {
      return raw;
    }
  };

  const redactUrl = (raw) => {
    try {
      const parsed = new URL(raw);
      parsed.username = "";
      parsed.password = "";
      for (const name of parsed.searchParams.keys()) {
        if (/^(uid|gui|sign|gsn|token|authorization|password|email|username|api[-_]?key|session|subid)$/i.test(name)) {
          parsed.searchParams.set(name, "[redacted]");
        }
      }
      return parsed.toString();
    } catch {
      return raw;
    }
  };

  const decodeHtmlBody = (body, contentType = "") => {
    const headerMatch = /charset=([a-z0-9_-]+)/i.exec(contentType ?? "");
    const headLatin1 = body.subarray(0, 2048).toString("latin1");
    const metaMatch =
      /<meta[^>]+charset=["']?([a-z0-9_-]+)/i.exec(headLatin1) ??
      /<meta[^>]+content=["'][^"']*charset=([a-z0-9_-]+)/i.exec(headLatin1);
    const charset = (headerMatch?.[1] ?? metaMatch?.[1] ?? "utf-8").toLowerCase();
    try {
      return new TextDecoder(charset).decode(body);
    } catch {
      return body.toString("utf8");
    }
  };

  const sendSingleRequest = (rid) => {
    const req = store.get(rid);
    if (!req || req.kind !== "request" || !req.url) {
      return -9;
    }
    const headers = { ...req.headers };
    const transportReq = {
      method: req.method,
      url: req.url,
      headers,
      body: req.body ? Buffer.from(req.body) : null,
    };
    const record = {
      method: req.method,
      url: redactUrl(req.url),
      headers,
    };
    requests.push(record);
    try {
      const res = transport(transportReq);
      const resHeaders = res.headers ?? {};
      req.response = {
        status: res.status ?? 200,
        url: res.url ?? req.url,
        headers: resHeaders,
        body: Buffer.isBuffer(res.body) ? res.body : Buffer.from(res.body ?? ""),
      };
      record.status = req.response.status;
      const challenge = resHeaders["cf-mitigated"] ?? resHeaders["CF-Mitigated"];
      if (challenge) {
        record.challenge = challenge;
      }
      return 0;
    } catch (error) {
      req.error = error;
      record.error = error.message;
      return -10;
    }
  };

  const imports = {
    env: {
      print(ptr, len) {
        logs.push(readMemString(ptr, len));
      },
      abort() {
        throw new Error(`WASM aborted${logs.length ? `: ${logs[logs.length - 1]}` : ""}`);
      },
      sleep() {},
      send_partial_result() {},
    },
    std: {
      destroy(rid) {
        store.delete(rid);
      },
      buffer_len(rid) {
        const item = store.get(rid);
        if (item === undefined || item === null) {
          return -1;
        }
        if (item instanceof Uint8Array) {
          return item.length;
        }
        if (typeof item === "string") {
          return encoder.encode(item).length;
        }
        return -1;
      },
      read_buffer(rid, ptr, size) {
        const item = store.get(rid);
        if (item === undefined || item === null) {
          return -1;
        }
        const bytes = item instanceof Uint8Array ? item : typeof item === "string" ? encoder.encode(item) : null;
        if (!bytes) {
          return -1;
        }
        if (size > bytes.length) {
          return -2;
        }
        new Uint8Array(memory.buffer, ptr, size).set(bytes.subarray(0, size));
        return 0;
      },
      current_date() {
        return Date.now() / 1000;
      },
      utc_offset() {
        return BigInt(new Date().getTimezoneOffset() * 60);
      },
      parse_date(strPtr, strLen, fmtPtr, fmtLen) {
        const text = readMemString(strPtr, strLen);
        const fmt = readMemString(fmtPtr, fmtLen);
        return parseSimpleDate(text, fmt);
      },
    },
    defaults: {
      get(keyPtr, keyLen) {
        const key = readMemString(keyPtr, keyLen);
        if (!settings.has(key)) {
          return -2;
        }
        const val = settings.get(key);
        if (val instanceof Uint8Array) {
          return put(val);
        }
        const encoded = encodeDefaultValue(val);
        if (!encoded) {
          return -2;
        }
        return put(encoded);
      },
      set(keyPtr, keyLen, kind, valuePtr) {
        const key = readMemString(keyPtr, keyLen);
        if (kind === 6 || valuePtr === 0) {
          settings.delete(key);
          return 0;
        }
        const view = new DataView(memory.buffer);
        const totalLen = view.getUint32(valuePtr, true);
        const payload = new Uint8Array(memory.buffer, valuePtr + 8, totalLen - 8).slice();
        const reader = new PostcardReader(payload);
        if (kind === 0) {
          settings.set(key, payload);
        } else if (kind === 1) {
          settings.set(key, reader.bool());
        } else if (kind === 2) {
          settings.set(key, reader.i32());
        } else if (kind === 3) {
          settings.set(key, reader.f32());
        } else if (kind === 4) {
          settings.set(key, reader.str());
        } else if (kind === 5) {
          settings.set(key, reader.vec(() => reader.str()));
        }
        return 0;
      },
    },
    net: {
      init(methodIndex) {
        const method = HTTP_METHODS[methodIndex] ?? "GET";
        return put({
          kind: "request",
          method,
          url: "",
          headers: {},
          body: null,
          response: null,
        });
      },
      set_url(rid, ptr, len) {
        const req = store.get(rid);
        if (!req || req.kind !== "request") {
          return -1;
        }
        req.url = readMemString(ptr, len);
        return 0;
      },
      set_header(rid, kPtr, kLen, vPtr, vLen) {
        const req = store.get(rid);
        if (!req || req.kind !== "request") {
          return -1;
        }
        req.headers[readMemString(kPtr, kLen)] = readMemString(vPtr, vLen);
        return 0;
      },
      set_body(rid, ptr, len) {
        const req = store.get(rid);
        if (!req || req.kind !== "request") {
          return -1;
        }
        req.body = readMemBytes(ptr, len);
        return 0;
      },
      set_timeout() {
        return 0;
      },
      set_rate_limit() {},
      send(rid) {
        return sendSingleRequest(rid);
      },
      send_all(ptr, len) {
        const view = new DataView(memory.buffer);
        let failed = false;
        for (let i = 0; i < len; i += 1) {
          const rid = view.getInt32(ptr + i * 4, true);
          const status = sendSingleRequest(rid);
          if (status !== 0) {
            view.setInt32(ptr + i * 4, status, true);
            failed = true;
          }
        }
        return failed ? -10 : 0;
      },
      data_len(rid) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        return req.response.body.length;
      },
      read_data(rid, ptr, size) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        if (size > req.response.body.length) {
          return -6;
        }
        new Uint8Array(memory.buffer, ptr, size).set(req.response.body.subarray(0, size));
        return 0;
      },
      get_image() {
        return -12;
      },
      get_header(rid, kPtr, kLen) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        const key = readMemString(kPtr, kLen).toLowerCase();
        for (const [k, v] of Object.entries(req.response.headers)) {
          if (k.toLowerCase() === key) {
            return put(String(v));
          }
        }
        return -7;
      },
      get_status_code(rid) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        return req.response.status;
      },
      get_url(rid) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        return put(req.response.url ?? req.url);
      },
      html(rid) {
        const req = store.get(rid);
        if (!req?.response) {
          return -8;
        }
        const text = decodeHtmlBody(req.response.body, req.response.headers["content-type"]);
        return put(makeHtmlDoc(text, req.response.url ?? req.url));
      },
    },
    html: {
      parse(htmlPtr, htmlLen, basePtr, baseLen) {
        const htmlText = readMemString(htmlPtr, htmlLen);
        const baseUrl = readMemString(basePtr, baseLen);
        return put(makeHtmlDoc(htmlText, baseUrl));
      },
      parse_fragment(htmlPtr, htmlLen, basePtr, baseLen) {
        const htmlText = readMemString(htmlPtr, htmlLen);
        const baseUrl = readMemString(basePtr, baseLen);
        return put(makeHtmlDoc(htmlText, baseUrl));
      },
      escape(ptr, len) {
        const text = readMemString(ptr, len)
          .replace(/&/g, "&amp;")
          .replace(/</g, "&lt;")
          .replace(/>/g, "&gt;")
          .replace(/"/g, "&quot;");
        return put(text);
      },
      unescape(ptr, len) {
        const $ = load(`<div>${readMemString(ptr, len)}</div>`);
        return put($("div").text());
      },
      kind(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return 0;
        }
        return 5;
      },
      select(rid, qPtr, qLen) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const query = readMemString(qPtr, qLen);
        try {
          const found = item.nodes.find(query);
          if (!found || found.length === 0) {
            return -5;
          }
          return put(wrapHtml(item.$, found, item.baseUrl));
        } catch {
          return -4;
        }
      },
      select_first(rid, qPtr, qLen) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const query = readMemString(qPtr, qLen);
        try {
          const found = item.nodes.find(query).first();
          if (!found || found.length === 0) {
            return -5;
          }
          return put(wrapHtml(item.$, found, item.baseUrl));
        } catch {
          return -4;
        }
      },
      size(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return item.nodes.length;
      },
      get(rid, index) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        if (index < 0 || index >= item.nodes.length) {
          return -5;
        }
        return put(wrapHtml(item.$, item.nodes.eq(index), item.baseUrl));
      },
      first(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html" || item.nodes.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, item.nodes.first(), item.baseUrl));
      },
      last(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html" || item.nodes.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, item.nodes.last(), item.baseUrl));
      },
      attr(rid, kPtr, kLen) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const key = readMemString(kPtr, kLen);
        if (key.startsWith("abs:")) {
          const raw = item.nodes.first().attr(key.slice(4));
          if (raw === undefined) {
            return -5;
          }
          return put(resolveAbsAttr(raw, item.baseUrl));
        }
        const val = item.nodes.first().attr(key);
        if (val === undefined) {
          return -5;
        }
        return put(val);
      },
      has_attr(rid, kPtr, kLen) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return 0;
        }
        const key = readMemString(kPtr, kLen);
        return item.nodes.first().attr(key) !== undefined ? 1 : 0;
      },
      text(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const normalized = item.nodes.text().replace(/\s+/g, " ").trim();
        return put(normalized);
      },
      untrimmed_text(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.nodes.text());
      },
      own_text(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const text = item.nodes
          .first()
          .contents()
          .filter((_, el) => el.type === "text")
          .text()
          .replace(/\s+/g, " ")
          .trim();
        return put(text);
      },
      data(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.nodes.first().html() ?? item.nodes.text() ?? "");
      },
      html(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.nodes.first().html() ?? "");
      },
      outer_html(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.$.html(item.nodes.first()) ?? "");
      },
      id(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const val = item.nodes.first().attr("id");
        if (val === undefined) {
          return -5;
        }
        return put(val);
      },
      tag_name(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const el = item.nodes.first().get(0);
        return put(el?.tagName ?? el?.name ?? "");
      },
      class_name(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.nodes.first().attr("class") ?? "");
      },
      has_class(rid, ptr, len) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return 0;
        }
        return item.nodes.first().hasClass(readMemString(ptr, len)) ? 1 : 0;
      },
      parent(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const p = item.nodes.first().parent();
        if (!p || p.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, p, item.baseUrl));
      },
      children(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const c = item.nodes.first().children();
        if (!c || c.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, c, item.baseUrl));
      },
      child_nodes(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(wrapHtml(item.$, item.nodes.first().contents(), item.baseUrl));
      },
      siblings(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const s = item.nodes.first().siblings();
        if (!s || s.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, s, item.baseUrl));
      },
      next(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const n = item.nodes.first().next();
        if (!n || n.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, n, item.baseUrl));
      },
      previous(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        const p = item.nodes.first().prev();
        if (!p || p.length === 0) {
          return -5;
        }
        return put(wrapHtml(item.$, p, item.baseUrl));
      },
      base_uri(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        return put(item.baseUrl ?? "");
      },
      remove(rid) {
        const item = store.get(rid);
        if (!item || item.kind !== "html") {
          return -1;
        }
        item.nodes.remove();
        return 0;
      },
      set_attr() {
        return 0;
      },
      remove_attr() {
        return 0;
      },
      set_text() {
        return 0;
      },
      set_html() {
        return 0;
      },
      prepend() {
        return 0;
      },
      append() {
        return 0;
      },
      add_class() {
        return 0;
      },
      remove_class() {
        return 0;
      },
    },
  };

  const module = new WebAssembly.Module(wasmBytes);
  const instance = new WebAssembly.Instance(module, imports);
  exports = instance.exports;
  memory = exports.memory;

  if (typeof exports.start === "function") {
    exports.start();
  }

  const handleResult = (ptr) => {
    if (ptr < 0) {
      const names = {
        "-2": "Unimplemented",
        "-3": "RequestError",
        "-4": "HtmlError",
        "-5": "JsError",
        "-6": "CanvasError",
        "-7": "Utf8Error",
        "-8": "JsonParseError",
        "-9": "DeserializeError",
      };
      throw new Error(`AidokuError(${names[String(ptr)] ?? ptr})`);
    }
    const view = new DataView(memory.buffer);
    const length = view.getUint32(ptr, true);
    if (length === 0xffffffff) {
      const strLen = view.getUint32(ptr + 8, true) - 12;
      const message = readMemString(ptr + 12, strLen);
      exports.free_result(ptr);
      throw new Error(`SourceError: ${message}`);
    }
    const payload = new Uint8Array(memory.buffer, ptr + 8, length - 8).slice();
    exports.free_result(ptr);
    return payload;
  };

  return {
    exports,
    requests,
    logs,
    settings,
    getSearchMangaList(query = null, page = 1, filters = []) {
      const queryPtr = query == null ? -1 : put(String(query));
      const w = new PostcardWriter();
      w.vec(filters, (f) => encodeFilterValue(w, f));
      const filterPtr = put(w.finish());
      try {
        const res = exports.get_search_manga_list(queryPtr, page, filterPtr);
        return decodeMangaPageResult(new PostcardReader(handleResult(res)));
      } finally {
        if (queryPtr >= 0) {
          store.delete(queryPtr);
        }
        store.delete(filterPtr);
      }
    },
    getMangaList(listing, page = 1) {
      const w = new PostcardWriter();
      encodeListing(w, listing);
      const listingPtr = put(w.finish());
      try {
        const res = exports.get_manga_list(listingPtr, page);
        return decodeMangaPageResult(new PostcardReader(handleResult(res)));
      } finally {
        store.delete(listingPtr);
      }
    },
    getMangaUpdate(manga, needsDetails = true, needsChapters = true) {
      const w = new PostcardWriter();
      encodeManga(w, typeof manga === "string" ? { key: manga } : manga);
      const mangaPtr = put(w.finish());
      try {
        const res = exports.get_manga_update(mangaPtr, needsDetails ? 1 : 0, needsChapters ? 1 : 0);
        return decodeManga(new PostcardReader(handleResult(res)));
      } finally {
        store.delete(mangaPtr);
      }
    },
    getPageList(manga, chapter) {
      const wm = new PostcardWriter();
      encodeManga(wm, typeof manga === "string" ? { key: manga } : manga);
      const wc = new PostcardWriter();
      encodeChapter(wc, typeof chapter === "string" ? { key: chapter } : chapter);
      const mangaPtr = put(wm.finish());
      const chapterPtr = put(wc.finish());
      try {
        const res = exports.get_page_list(mangaPtr, chapterPtr);
        const reader = new PostcardReader(handleResult(res));
        return reader.vec(() => decodePage(reader));
      } finally {
        store.delete(mangaPtr);
        store.delete(chapterPtr);
      }
    },
    getImageRequest(url, context = null) {
      if (typeof exports.get_image_request !== "function") {
        return { method: "GET", url, headers: {} };
      }
      const wu = new PostcardWriter();
      wu.str(url);
      const urlPtr = put(wu.finish());
      let ctxPtr = -1;
      if (context) {
        const wc = new PostcardWriter();
        wc.map(context, (k) => wc.str(k), (v) => wc.str(v));
        ctxPtr = put(wc.finish());
      }
      try {
        const res = exports.get_image_request(urlPtr, ctxPtr);
        const reqPtr = new PostcardReader(handleResult(res)).i32();
        const req = store.get(reqPtr);
        store.delete(reqPtr);
        return req ? { method: req.method, url: req.url, headers: { ...req.headers } } : { method: "GET", url, headers: {} };
      } finally {
        store.delete(urlPtr);
        if (ctxPtr >= 0) {
          store.delete(ctxPtr);
        }
      }
    },
    handleNotification(notification) {
      const w = new PostcardWriter();
      w.str(notification);
      const ptr = put(w.finish());
      try {
        exports.handle_notification(ptr);
      } finally {
        store.delete(ptr);
      }
    },
    handleDeepLink(url) {
      const w = new PostcardWriter();
      w.str(url);
      const ptr = put(w.finish());
      try {
        const res = exports.handle_deep_link(ptr);
        return decodeDeepLinkResult(new PostcardReader(handleResult(res)));
      } finally {
        store.delete(ptr);
      }
    },
  };
}

export function isV7Wasm(wasmBytes) {
  const module = new WebAssembly.Module(wasmBytes);
  return WebAssembly.Module.exports(module).some((item) => item.name === "get_search_manga_list");
}

export function buildDefaultFiltersV7(filterConfig) {
  return (filterConfig ?? []).flatMap((filter) => {
    if (filter.type === "select") {
      const value = filter.default ?? filter.ids?.[0] ?? filter.options?.[0] ?? "";
      return [{ type: "select", id: filter.id, value: String(value) }];
    }
    if (filter.type === "sort") {
      return [
        {
          type: "sort",
          id: filter.id,
          index: filter.default?.index ?? 0,
          ascending: Boolean(filter.default?.ascending ?? false),
        },
      ];
    }
    return [];
  });
}
