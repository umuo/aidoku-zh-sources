# 当前进度与交接

> 新电脑上的 Codex 请先读根目录 `AGENTS.md`，再读本文件。每次推送前更新本文件并随代码一起提交；实际状态以 Git、代码和 Actions 为准。

## 全部 24 个已发布图源迁移至 Aidoku 0.7+ 新版 SDK（AidokuRunner）

- 更新时间：2026-12-12 09:56（北京时间）。任务状态：**全部 24 个已发布中文图源源码、资源、安装包、双索引、验证宿主、回归测试与 CI 均已迁移至 Aidoku 0.7+（`aidoku-rs 0.3` / `AidokuRunner` ABI），本地全部验证通过，待本次提交推送并核对远端 GitHub Actions 部署**。
- 本轮完成与关键文件：
  - **Cargo Workspace 与 SDK 统一**：根目录新增 `Cargo.toml` 与统一 `Cargo.lock`（管理全部 24 个已发布图源 crate，移除各 crate 独立的旧 `Cargo.lock`），锁定 `aidoku-rs` rev `ae6485e3c14ecd1fd5497d170eae884c68d04a87`（与 Aidoku 0.9 绑定的 `AidokuRunner` rev `2ed3f0d395` 对齐），使用 Rust stable（edition 2024）编译，不再依赖旧版 `nightly-2025-01-01`。
  - **24 个已发布图源全部迁移与版本 +1**：保持全部图源 `id`、漫画 `key` 和章节 `key` 格式不变以无缝保留用户既有书架；`res/Icon.png` 全部统一为小写 `res/icon.png`；`res/source.json` 升级为 `languages`、`contentRating`、`minAppVersion: "0.7.0"` 与带 `id` 的 `listings`；`res/filters.json` 迁移为 Aidoku 0.7 `select`/`sort`/`multi-select`/`text` 结构（移除旧版 `title`/`group`/`author` 类型）；各 `src/*.rs` 改用 `Source`、`ListingProvider`、`ImageRequestProvider` 等 trait + `register_source!` 宏。其中 `zh.zerobywns` v12 同步兼容了上游新版 `zjinfoimages.push(...)` 图片脚本。
  - **已同步至 `public/` 的 24 个新版本**：`zh.18mh` v2、`zh.bakamh` v4、`zh.baozimh1` v7、`zh.baozimh2` v9、`zh.bilicomic` v6、`zh.copymanga` v14、`zh.dingmanhua` v2、`zh.godamanga` v11、`zh.guazimanhua` v3、`zh.gufengmh` v4、`zh.hanime1` v4、`zh.ho5ho` v3、`zh.komiic` v4、`zh.manhuabika` v2、`zh.manhuadb` v2、`zh.manhuaren` v3、`zh.mkzhan` v2、`zh.msxhm` v8（源码目录 `src/rust/zh.mxshm`）、`zh.mycomic` v3、`zh.noy1` v4、`zh.wnacg` v6、`zh.yandanshe` v2、`zh.zaimanhua` v2、`zh.zerobywns` v12；同步生成对应 `public/sources/*.aix`、`public/icons/*.png` 以及带 `"minAppVersion": "0.7.0"` 的 `public/index.json`、`public/index.min.json`。10 个已弃用源与暂停的 `zh.se8` 保持未发布、未修改。
  - **验证宿主、打包脚本、测试与 CI**：新增 `tools/source-check/host-v7.mjs`（Aidoku 0.7 Postcard WASM 宿主）与 `tools/source-check/host-v7.test.mjs`；更新 `tools/source-check/package.py`、`tools/source-check/audit.mjs`、`tools/source-check/health.mjs`、`src/rust/zh.baozimh2/tests/reader.test.mjs`、全部 10 份单源 `.test.mjs` 及 `.github/workflows/build.yml`（新增 `Payload/icon.png`、`minAppVersion: "0.7.0"` 及 Aidoku 0.7 WASM 必填导出校验）。
- 验证结果与未验证项：
  - **编译与格式**：`cargo build --workspace --target wasm32-unknown-unknown --release` 24/24 零错误零警告通过；`cargo fmt --all -- --check` 与 `git diff --check` 通过。
  - **自动化回归测试**：`node --test src/rust/zh.baozimh2/tests/reader.test.mjs tools/source-check/*.test.mjs` 全部 **58 / 58 通过**（覆盖 14 个新版 0.7 图源包及旧版宿主兼容）。
  - **CI 校验与 Swift `AidokuRunner` 模型校验**：本地运行 CI 同款 Python 包/索引校验（24 包）与 Node WASM 0.7 导出校验（24 包）均通过；使用 Aidoku 0.9 / `AidokuRunner` 同款 Swift `Codable` 模型校验全部 24 个 `.aix` 包的 `Payload/source.json`、`Payload/icon.png`、76 个过滤器、7 组设置与双索引均解码通过。
  - **代表性实站端到端校验（通过 `tools/source-check/health.mjs` + 0.7 WASM）**：
    - 全链路 PASS（列表、搜索、详情、目录及真实图片字节 HTTP 200/206）：`zh.guazimanhua` v3、`zh.zaimanhua` v2、`zh.komiic` v4、`zh.ho5ho` v3、`zh.zerobywns` v12（5 源）。
    - 部分通过：`zh.mkzhan` v2（列表/搜索/详情/983 章/首章 14 页 WebP 206 通过，最新章为 VIP 受限）；`zh.dingmanhua` v2（列表/搜索/详情/目录/页表解析通过，上游图片 CDN 当前返回 HTTP 522）。
    - 上游防护拦截（CLI 环境）：`zh.baozimh2` v9 与 `zh.godamanga` v11（列表/搜索/详情通过，`v2.apikk.top` 触发 Cloudflare 验证）；`zh.baozimh1` v7（触发 Cloudflare 验证）。
  - **未验证项**：其余需登录/地区/防护限制源的实站全链路阅读，以及 Aidoku 0.9 真机端逐源更新与阅读体验。
- 发布状态：上一轮新版列表格式迁移已提交为 `8dda8d0` 并通过 [GitHub Actions Run `48910592432`](https://github.com/umuo/aidoku-zh-sources/actions/runs/48910592432)；本轮 24 源 0.7+ 迁移产物已完成本地打包与验证，待本次推送至 `main` 后核对 Actions 结果。
- 常用构建与验证命令（仓库相对路径，需 Rust stable + `wasm32-unknown-unknown`、Python 3、Node.js 22）：
  - 全量编译：`cargo build --workspace --target wasm32-unknown-unknown --release`
  - 打包指定源：`python3 tools/source-check/package.py zh.guazimanhua`（如需复用同版本追加 `--allow-same-version`）
  - 回归测试：`npm ci --prefix tools/source-check --ignore-scripts --no-audit --no-fund && node --test src/rust/zh.baozimh2/tests/reader.test.mjs tools/source-check/*.test.mjs`
  - 单源实站检查：`node tools/source-check/health.mjs zh.guazimanhua`
- 下一步：推送后确认 GitHub Actions 校验与部署通过，由用户在 Aidoku 0.9 中刷新图源列表并更新体验新版图源。

## 图源列表转换为 Aidoku 新版订阅格式

- 更新时间：2026-12-12 09:05（北京时间）。任务状态：**24 个已发布图源索引、打包与校验工具、CI 及 README 均已切换为 Aidoku 新版图源列表格式（本地已完成验证，待提交推送与设备端更新订阅测试）**。
- 关键文件与变更：
  - `public/index.json`、`public/index.min.json`：由旧版顶层数组升级为 Aidoku `CodableSourceList` 对象格式（顶层含 `name`、`feedbackURL`、`sources`），全部 24 项转为 `ExternalSourceInfo` 新字段（`id`、`name`、`version`、`iconURL`、`downloadURL`、`languages`、`contentRating`、`baseURL`），与对应 `.aix` 内 `Payload/source.json` 一致；图源包本身仍保持兼容旧版 0.6 运行时，Aidoku 安装时按包探测自动兼容。
  - `.github/workflows/build.yml`、`tools/source-check/package.py`、`tools/source-check/health.mjs`、`tools/source-check/audit.mjs`：全面切换并校验新版对象索引结构与 `downloadURL`/`iconURL`/`languages`/`contentRating`/`baseURL` 字段。
  - `README.md`：订阅链接更新为指向 `index.min.json` 完整路径（GitHub Raw 及 jsDelivr），补充从旧目录 URL（`/public/`）切换为 `index.min.json` 的升级提示。
- 验证：CI 同款新版对象索引与 24 包元数据/ZIP/图标/WASM 头校验通过；使用 Aidoku 同款 Swift `CodableSourceList` / `ExternalSourceInfo` 模型实测 `public/index.json` 与 `public/index.min.json` 解码通过，GitHub Raw、jsDelivr 与 GitHub Pages 三种订阅地址下的全部 24 项 `fileURL`/`iconURL` 相对解析通过；`src/rust/zh.baozimh2/tests/reader.test.mjs` 7/7 通过；`package.py` / `health.mjs` / `audit.mjs` 语法检查与 `git diff --check` 通过。未验证项：`tools/source-check/*.test.mjs`（本地未安装 `node_modules`）、Aidoku 真机添加新版订阅实测。
- 发布状态：嗨皮漫画弃用与动漫狂复查已提交为 `629ba87`，本轮新版订阅格式转换随本次提交一并推送至 `main`，部署结果以远端 GitHub Actions 为准。
- 已知注意与下一步：已订阅旧目录地址 `.../public/` 的用户，推送部署后需在 Aidoku「设置」>「图源列表」改订 `.../public/index.min.json`（因客户端对目录地址仍按旧数组解析）；下一步待确认 Actions 部署成功后，由用户在 Aidoku 实测添加新版订阅、刷新列表与下载安装包，并复测 Zero v11。

## 嗨皮漫画弃用移出索引与动漫狂复查

- 更新时间：2026-12-12 08:48（北京时间）。任务状态：**嗨皮漫画弃用与索引移出、动漫狂复查均已完成（本地待提交与推送）**。
- 本轮完成与关键文件：
  - 嗨皮漫画（`zh.happymh`）：实测 `https://m.happymh.com/`、`https://www.happymh.com/` 及列表 API 均在 TLS 握手阶段断开（`SSL_ERROR_SYSCALL`）；交叉核对社区反馈与 `keiyoushi/extensions-source#18439` / `#18625`，确认站点已于 2026 年 8 月中旬永久关站、无官方新域名。按 `zh.cartoonmad` 约定在 `src/rust/zh.happymh/res/source.json` 添加 `"deprecated": true`，从 `public/index.json` 与 `public/index.min.json` 移出（索引由 25 项减为 24 项），同步更新 `README.md`、`docs/SOURCE_AUDIT.md`、`docs/SOURCE_HEALTH.md` 和 `docs/source-health/2026-10-29/zh.happymh.json`；保留源码、图标与 `public/sources/zh.happymh-v1.aix`。
  - 动漫狂（`zh.cartoonmad`）：复查 `https://www.cartoonmad.com/`、`http://www.cartoonmad.com/` 与 `https://cartoonmad.com/` 仍返回跳转 `/lander` 的 114 字节页面，落地页仍为 GoDaddy 域名出售页；`https://m.cartoonmad.com/` TLS 报 `tlsv1 unrecognized name`。未恢复，维持弃用状态。
- 验证：执行 CI 同款 24 包与双索引一致性/ZIP/图标/元数据/WASM 头校验通过，35 份源码清单统计核对通过（25 未弃用 / 10 已弃用），`src/rust/zh.baozimh2/tests/reader.test.mjs` 7/7 通过，`git diff --check` 通过。未执行项：`tools/source-check/*.test.mjs`（本地未安装 `tools/source-check/node_modules`，本轮未修改 WASM 或检查宿主代码）、真机刷新验证。
- 发布状态：本轮仅完成本地改动，尚未提交或推送；远端 `origin/main` 仍为 `43d5d6b`（Zero v11）。
- 待办：待用户确认后提交并推送到 `main`，由 GitHub Actions 部署更新后的 `public/`；Zero v11 真机复测待用户进行。

## Zero 搬运网 v11 章节解析修复

- 更新时间：2026-12-11 17:28（北京时间）。用户确认《懒觉侠》第 1 话在 Safari 可读，Aidoku 显示“加载章节失败”。该提示在页列表为空时触发。
- 根因是 v10 调用 `json::parse` 直接解析单个图片地址。Aidoku 旧版 `WasmJson` 只返回 JSON 对象或数组，原测试宿主接受标量字符串，漏掉了故障。`src/rust/zh.zerobywns/src/lib.rs` 将每条地址包入单元素数组，保留转义和页序；`tools/source-check/host.mjs` 对齐旧版宿主限制。
- 验证：同一份《懒觉侠》第 1 话实站响应（作品 `23517`、章节 `728248`）输入两个实际 WASM，v10 复现失败，v11 返回全部 188 页，地址与顺序逐项一致。v11 首图实站返回 HTTP 200 JPEG。Rust nightly 锁定 SDK 编译、45 项工具回归、7 项包子漫画 2 回归、25 个包与双索引校验、Rustfmt 和差异检查均通过。v11 尚未真机复测。
- 发布：GitHub Raw 和 jsDelivr 仍为 `468b5c7` 的 v10。本地 `public/` 已同步 v11 包、图标和双索引，待推送部署后由用户在 Aidoku 更新图源并复测第 1 话。

## 瓜子漫画 v2 单章加载修复

- 更新时间：2026-12-02 13:03（北京时间）。瓜子漫画单章缺图已在 v2 修复，用户在 Aidoku 实测确认可以正常阅读。
- 实站复现：《谜样的爱子》31 话和第 32 回分别有 39、40 张阅读图，旧选择器均匹配 0 张。站点改用 `comic-page-stream` 容器，第 32 回首图在浏览器正常加载。
- `src/rust/zh.guazimanhua/src/lib.rs` 优先读取新容器，保留旧容器回退、原有页序、图片 Referer 及章节 ID。资源升至 v2，已同步安装包、图标与两份索引。
- 自动化验证：使用仓库锁定的 SDK 和依赖，以 Rust 1.92 nightly 离线编译。25 个安装包与双索引校验、45 项图源工具回归、7 项包子漫画 2 回归、Rustfmt 和差异检查均通过。
- 已确认发布：瓜子漫画 v2 已推送至 `main`，提交为 `2ee2c38`，[Actions 部署成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/46813702744)。`public/` 已同步，瓜子漫画 v2 后续待办无。

## 包子漫画 1 v6 设备反馈

- 更新时间：2026-10-29 09:19（北京时间）。
- 最新设备反馈与复核：用户切换 GitHub 原始订阅地址后可获取新版本，但包子漫画 1 v6 首页仍无法加载。复核主页与默认列表 API 均返回 HTTP 403、`error: challenge_required` 和 `/__gatekeeper_challenge/start` 验证入口；验证页标题为“正在验证浏览器”，需要 JavaScript。v6 的解析修复仍有效，但不能据此认定设备端可用。
- 当前跟进结论：包子漫画 1 受自建 Gatekeeper 验证阻塞。核对 Aidoku 官方 main 的旧版网络宿主与 CloudflareHandler：自动处理依赖 Cloudflare 响应标记及 `cf_clearance`，不匹配本站 nginx / Gatekeeper 响应；本仓库锁定的旧版 SDK 没有可直接调用的 WebView 验证接口。暂不生成无法解决问题的新版本；需要应用端支持该验证流程并共享合法验证状态，或站点提供受支持的访问方式。用户安装的 Aidoku 具体版本与设备验证状态尚未核实。
- 用户确认改用 GitHub 原始订阅地址后可获取更新；jsDelivr 访问链路仍存在缓存或加载差异，具体设备缓存原因未核实。
- 诊断已同步至逐源审计，保留 v6。后续待应用端兼容验证流程并复测设备。

## 包子漫画 2 v8 发布交接

- 更新时间：2026-10-30 19:16（北京时间）。
- 当前任务：包子漫画 2 所有作品只显示 40 章，用户举例《斗破苍穹》。**已定位旧接口截断，v8 改用完整目录，待推送部署和用户设备复测。**
- 根因和实站证据：v7 目录仍请求 `/api/manga/get?mid=…`，实站《我！天命大反派》（mid=5）只返回前 20 + 后 20 章；`/api/v2/manga/get?mid=5&mode=all` 返回 343 个不重复章节。`mode=all` 不能省略，v2 缺省请求只返回 20 章。《斗破苍穹》（mid=76）旧接口同样恰好 40 章，完整目录最初多次超时，定向重试成功返回 681 个不重复章节。
- 本轮变更：仅切换包子漫画 2 目录请求，保留原漫画/章节 ID、倒序输出和既有阅读协议；资源升 v8，同步 `public/sources/zh.baozimh2-v8.aix`、图标及双索引，仍共 25 源。新增“旧接口首尾 40 章/新版全部 85 章”实际 WASM 回归。
- 验证：旧 v7 在新版目录断言下 5 通过/2 失败；新包 7/7 通过。两部作品 343 / 681 章实站 HTTP 200 响应输入实际 v8 WASM 后，所有章节 ID、唯一性、顺序逐项一致；另 44 项宿主/其他源回归通过。Rust release 编译、Rustfmt、25 包与双索引/版本/图标/WASM 一致性通过。未执行本轮设备阅读验证，不把目录修复等同于用户设备已通过。
- 当前发布：包子漫画 2 v7 先前用户确认可读，本轮 v8 已完成本地打包，待本次提交推送与 CI 核对。zero v10 `468b5c7` 已部署成功；复测失败记录 `1866cdf` 已推送，Actions 成功。
- 已知问题：zero v10 用户明确复测“没有用”，仍未修复。此前 46 页解析/请求头测试不能替代阅读；等待网页公开图片 URL、阅读器失败阶段和 App 版本，不再盲发 v11。其余源维修按健康报告安排。
- 下一步：确认 v8 部署成功，用户在 Aidoku 更新包子漫画 2 至 v8 后刷新漫画详情/章节列表，复查超过 40 章及中间章节；原书架 ID 保留，无需删除重加。
- 环境：依赖缓存位于外置盘，包子漫画 2 使用 `nightly-2025-01-01` 和锁定 SDK，构建需显式设置对应 `RUSTC`，与下方瓜子漫画命令相同，仅替换 manifest。浏览器工具不可用，实站证据来自公开 HTTP 接口；不读取用户 Cookie/账号或更改代理/DNS。

## 已完成的原逐源审计（保留远程最终交接）

- 更新时间：2026-10-29 09:02（北京时间）。
- 任务状态：**本轮全部图源审计已完成**。33 个源码图源中，包子漫画 2（`zh.baozimh2` v7）按用户要求排除，其余 **32 / 32** 均已处理；结果为 PASS 4 / FIXED 6 / SKIP 22，无待检查源。
- 结果说明：PASS/FIXED 均有代表性完整阅读证据；SKIP 为已调查并记录无法恢复的访问、认证、地区或上游异常，不代表可用，也不一概认定永久关闭。每项证据和未验证范围见 [逐源审计记录](SOURCE_AUDIT.md)。
- 修复并验证：包子漫画1 v6、哔哩漫画 v5、HO5HO v2、漫小肆韩漫 v7（实际 ID `zh.msxhm`）、绅士漫画 v5、zero搬运网 v9。巴卡 v3、拷贝 v13、G站 v10 仅部分兼容修复，仍计 SKIP，完整阅读受限。
- 无需修改而通过：Komiic v3、漫画人 v2、漫客栈 v1、再漫画 v1。动漫狂原域名出售，已弃用并移出当前索引；其他弃用源未经完整验证不恢复发布。
- 最后修复：zero v9 兼容官方新域名、新旧布局及图片脚本；精确迁移失效旧默认地址，保留用户自定义地址和书架 ID。关键文件为该源 `src/lib.rs`、`src/helper.rs`、资源、`tools/source-check/zerobywns.test.mjs` 和 `public/`。
- 最终验证：33 个源码目录与审计表、32 条详细记录逐一对应，无 PENDING/IN_PROGRESS；34 组实际 WASM 回归通过（含既有包子漫画 2 的 6 组 CI 回归，未重新审计或修改该源）；24 个发布包 ZIP/版本/ID/图标/索引一致性通过，相关 Rustfmt、Prettier、差异检查通过。
- 实站边界：按源取代表性列表/搜索、详情、章节及首图，不批量下载漫画。绅士漫画等个别站点 CLI 被拦截时，以正常浏览器真实图片加载交叉验证；设备端仅包子漫画 2 有用户明确确认，不把服务器检查等同于所有设备可读。
- 已确认发布：zero v9 提交 `5192214`，[Actions 成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/40797580302)；绅士漫画 v5 `19ab802`，[Actions 成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/40796551643)；漫小肆 v7 `b51cb4a`，[Actions 成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/40795138367)。三份部署后安装包 SHA-256 与本地测试包一致，包内版本/ID 正确；`public/` 已同步。
- 更新检测：用户实际订阅本仓库 jsDelivr `@main/public/`，地址正确。最终两份索引 purge 均 finished，CF/FY 返回成功，复查 CDN 索引含漫小肆 v7、绅士漫画 v5、zero v9。CDN 清理不清除 App 本地缓存；README 已补正确入口及缓存说明，仍未收到设备刷新结果。
- 环境与工具：Node.js 22、Python 3.11+、Rust nightly + wasm 目标；命令见下文。检查器已补日期 ABI、禁止 curl URL 展开和查询参数脱敏。普通浏览器现可用；工具差异不能直接当成站点失败。
- 后续待办：**无**。将来如需重试 SKIP 项，先提供正常访问或有效认证条件，再按具体记录复核；不自动重新启动长期任务。本次仅提交最终结果和交接收尾，发布产物不再变更。

## 项目地图

本仓库为 Aidoku 中文图源集合，各站点独立编译为 WebAssembly，再与资源文件一起打包成 `.aix`。

| 位置                                         | 用途                                                 |
| -------------------------------------------- | ---------------------------------------------------- |
| `src/rust/zh.*`                              | Rust 图源 crate（24 个已发布源已统一迁移至 Aidoku 0.7+ / `aidoku-rs 0.3` Workspace） |
| `src/as/zh.*`                                | 两份已标记弃用的 AssemblyScript 图源                 |
| `res/source.json`                            | 图源 ID、名称、发布版本、站点地址等资源信息          |
| `public/sources/`                            | 实际供用户下载的 `.aix` 安装包                       |
| `public/icons/`                              | 索引引用的图标                                       |
| `public/index.json`、`public/index.min.json` | 两种格式的图源索引，解析后内容必须一致               |
| `.github/workflows/build.yml`                | 校验发布文件、测试包子漫画 2 插件、部署到 `gh-pages` |

当前有 35 个图源源码目录，其中 25 个未弃用、10 个弃用；当前发布索引包含 24 个图源（顶漫画 v1 已发布，韩漫库因站点暂停移出索引，动漫狂与嗨皮漫画因关站弃用并移出索引）。这是本次检查时的状态，后续增减时同步更新。

## 顶漫画 v1 本轮记录

- 2026-10-29：候选网站去重后仅新增 `zh.dingmanhua`，跳过 Aidoku Community 已有的 MangaBZ 及已有的再漫画。
- 完整目录通过 `POST /comic/{id}` 获取，避免网页 25 章限制；不执行站点 JavaScript，根据阅读页字面量生成图片 URL，零起始页序并设置 Referer。拼音地址保留书架 ID，并从详情章节链接解析数字 ID，用于完整目录和正文请求。
- 真实安装包已完成代表性完整阅读检查；首次自动化测试发现脚本文本接口合并换行，改用 `Node::data()` 后 6 组新增测试及实站完整链路通过。
- 拼音地址作品《十歲的最強魔導師》实站通过详情、25 章完整目录、首章 18 页及 HTTP 206 / WebP 首图。
- 已发布：提交 `0040a94`（`feat: add Dingmanhua source`），[Actions 成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/40887549188)，部署包与本地测试包一致。2026-10-29 用户明确确认此源可用；包、图标与双索引已同步。

## 瓜子漫画 v1 本轮记录


- 2026-10-29：根据用户指定网站新增 `zh.guazimanhua`，仅执行本次接入；同步远程后确认原逐源审计已完成。图标取自站点公开 favicon。
- 《从姑获鸟开始》（ID `14109`）的实际 WASM 完整链路通过；图片扩展名虽为 `.webp`，实站返回 JPEG，验证依据真实字节而非扩展名。
- 额外实站抽查：第二页 36 项、热血/更新组合筛选和《一人之下》搜索/详情通过；其目录为 812 个不重复章节，首章 18 页、最新章 19 页，两章首图均 HTTP 206 / JPEG。首次扩展抽查的图片 CDN 出现一次 TLS 连接错误，随后定向重试成功；这属于网络波动，不能保证所有网络环境稳定。
- 已发布：安装包为 `public/sources/zh.guazimanhua-v1.aix`，图标和两份索引均已同步。提交 `2b0ce76`（`feat: add Guazi Manga source`）已推送，[Actions 成功](https://github.com/umuo/aidoku-zh-sources/actions/runs/40865229467)，设备验证待用户进行。
- 新源编译使用 `nightly-2025-01-01`；不要直接套用下文其他源的滚动 nightly 命令。设置好外置盘 `CARGO_HOME` / `RUSTUP_HOME` 并将 Cargo 的 `bin` 加入 PATH 后，在仓库根目录执行：

```sh
RUSTC="$(rustup which --toolchain nightly-2025-01-01 rustc)" \
    cargo +nightly-2025-01-01 build \
    --manifest-path src/rust/zh.guazimanhua/Cargo.toml \
    --target wasm32-unknown-unknown --release --locked
node --test tools/source-check/guazimanhua.test.mjs
node tools/source-check/audit.mjs zh.guazimanhua
```

回归测试和默认实站检查读取 `public/` 的包；修改后需要先重新打包，避免误测旧产物。正式新版本用 `tools/source-check/package.py` 同步版本、安装包、图标和索引。

## 包子漫画 2 v8 目录修复

- 2026-10-30：用户反馈所有作品只有 40 章。《斗破苍穹》（mid=76）及《我！天命大反派》（mid=5）旧接口均复现首尾共 40 章；新版 `mode=all` 分别返回 681 / 343 章，实际 v8 WASM 完整保留两部作品所有 ID 与顺序。
- 只修改目录接口为 `/api/v2/manga/get?mid=…&mode=all`，同步 v8 包、图标和双索引；不改旧书架 ID、章节 ID、解码和图片请求。
- 新包 7 组回归及仓库 44 组宿主回归通过；本轮用户设备目录/阅读结果尚未验证。v7 历史设备可读反馈保留，但不再把它当作完整目录已验证。

## 包子漫画 2 v7 修复背景

症状：漫画详情能显示，进入阅读失败。详情走网页解析，阅读则依赖独立章节 API 和图片服务器。

已完成：

1. API 域名从 `api-get-v2.mgsearcher.com` 更新为 `v2.apikk.top`。
2. 章节图片接口从 `/api/chapter/getinfo` 更新为 `/api/v2/chapter/getinfo`。
3. 支持新图片列表编码：分段重排、每 7 字符交替反转、自定义字符表替换和 Base64 解码；保留旧明文数组兼容。
4. 按返回的 `line` 选择图片域名：`2` 使用 `c-nd2-1.6wm.top`，其他线路使用 `c-nd3-1.6wm.top`；不再使用写死的 `f40-1-4.g-mh.online`。
5. 对旧书架条目缺少数字漫画 ID 的情况，从详情补齐；对空列表、损坏编码和错误图片数据返回错误，避免崩溃或悄悄丢页。

关键文件：

- `src/rust/zh.baozimh2/src/lib.rs`：章节请求、ID 补齐、图片数据解析。
- `src/rust/zh.baozimh2/src/decoder.rs`：解码和图片 URL 生成。
- `src/rust/zh.baozimh2/tests/reader.test.mjs`：直接调用实际 WASM 导出的阅读接口，模拟宿主响应。
- `src/rust/zh.baozimh2/tests/fixtures/images.json`：已与站点原始解码器交叉核对的固定编码样本。
- `src/rust/zh.baozimh2/res/source.json`：版本 7。
- `public/sources/zh.baozimh2-v7.aix`、`public/icons/zh.baozimh2-v7.png`：已发布产物。

## 已完成的验证与发布

| 验证层次               | 结果                                                                       |
| ---------------------- | -------------------------------------------------------------------------- |
| Rust release 构建      | 通过，目标为 `wasm32-unknown-unknown`                                      |
| 实际 WASM 入口回归测试 | 6 组通过，覆盖编码/明文图片、线路、异常数据、旧书架 ID、章节列表和 Referer |
| 格式与差异检查         | Rustfmt、相关文件 Prettier、`git diff --check` 通过                        |
| 发布文件校验           | 25 个包的 ZIP 完整性、资源版本、图源 ID、语言、图标及 WASM 文件头通过      |
| GitHub Actions         | 发布任务成功，见下方链接                                                   |
| 公开安装包             | 已下载校验，与本地测试包一致                                               |
| 用户设备实测           | 用户确认阅读已恢复                                                         |

相关提交：

- `61d8f02`：阅读修复、回归测试和 v7 安装包。
- `6a7deb6`：修复发布流程，校验并部署已提交的旧版图源包；同步此前不一致的索引。
- 已确认成功的 [Actions 发布任务](https://github.com/umuo/aidoku-zh-sources/actions/runs/40643795880)。交接文档机制已于 `778bf81` 同步；第一阶段逐源审计及包子漫画 1 v6、巴卡漫画 v3 已于 `e002a3c` 发布，Actions 成功：https://github.com/umuo/aidoku-zh-sources/actions/runs/40647224330 。后续本轮变更的发布结果以实际 Actions 为准。

发布仓库为 `umuo/aidoku-zh-sources`。用户订阅入口（新版图源列表 JSON 完整路径）：

- [添加本仓库图源](https://aidoku.app/add-source-list/?url=https%3A%2F%2Fraw.githubusercontent.com%2Fumuo%2Faidoku-zh-sources%2Fmain%2Fpublic%2Findex.min.json)。
- [公开图源索引](https://raw.githubusercontent.com/umuo/aidoku-zh-sources/main/public/index.min.json)。

README 的“如何使用”已更正为本仓库 `umuo` 的添加链接和手动订阅地址。此前链接指向上游 `suiyuran`，已添加的旧订阅仍需在 App 中自行切换；不能把上游订阅当成本仓库发布地址。

## 新电脑上的验证方式

不要依赖上一台电脑的 `target/`、`node_modules/`、临时文件、绝对路径或聊天记录。`Cargo.lock`、测试样本和 `public/` 中的发布包均已提交到 Git。

先查看实际状态：

```sh
git status --short
git branch --show-current
git remote -v
git log -5 --oneline
```

**直接验证已发布的包**：需要 Python 3 和 Node.js 22，无需重新编译 Rust。在仓库根目录运行：

```sh
python3 - <<'PY'
import os
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

with tempfile.TemporaryDirectory() as directory:
    wasm = Path(directory) / "baozimh2.wasm"
    with ZipFile("public/sources/zh.baozimh2-v7.aix") as package:
        wasm.write_bytes(package.read("Payload/main.wasm"))
    env = dict(os.environ, BAOZIMH2_WASM_PATH=str(wasm))
    subprocess.run(
        ["node", "src/rust/zh.baozimh2/tests/reader.test.mjs"],
        env=env,
        check=True,
    )
PY
```

**修改 Rust 后重新编译**：需要 Rust nightly、WASM 目标及对应依赖。在仓库根目录运行：

```sh
rustup target add --toolchain nightly wasm32-unknown-unknown
RUSTC="$(rustup which --toolchain nightly rustc)" rustup run nightly cargo build \
    --manifest-path src/rust/zh.baozimh2/Cargo.toml \
    --target wasm32-unknown-unknown --release --locked
node src/rust/zh.baozimh2/tests/reader.test.mjs
rustup run nightly rustfmt --check src/rust/zh.baozimh2/src/lib.rs src/rust/zh.baozimh2/src/decoder.rs
git diff --check
```

显式设置 `RUSTC` 是为了避免部分电脑优先使用其他安装渠道的 `rustc`，导致 nightly 与 WASM 目标不匹配。若尚未安装 nightly，先通过 rustup 安装；不要因为新电脑缺少工具而无依据地更新 SDK 或锁文件。

发布包必须包含 `Payload/main.wasm` 和该图源 `res/` 内的资源。更新图源时同步版本号、`public/sources/`、`public/icons/` 及两份索引，然后按 CI 执行发布校验。只提交 Rust 源码不会自动生成新安装包。

## 已知限制与接续注意

- 本次调试时，命令行访问站点 API 曾触发 Cloudflare 验证；不能仅据此认定设备端不可用，用户实测已确认此次修复有效。
- 当前 CI 部署的是 Git 中的 `public/`，旧根目录 `build.sh` 仍保留原全量构建方式，未经重新验证，不应作为可靠的发布流程直接执行。
- 工作流使用自动提供的 `GITHUB_TOKEN` 和 `contents: write`，本次发布无需手动配置个人 Token。
- 本次只验证了包子漫画 2 阅读，不能据此声称其他 24 个发布图源均可正常访问。

## 里程碑

- 2026-10-28：完成包子漫画 2 v7 修复和发布；用户确认设备端可读。
- 2026-10-28：建立跨电脑交接文档与每次推送前更新规则。
- 2026-12-12：将全部 24 个已发布图源由 Aidoku 0.6 旧版 SDK 迁移至 Aidoku 0.7+（`aidoku-rs 0.3` / `AidokuRunner`），建立统一 Cargo Workspace 与 0.7 宿主/CI 校验体系。
- 2026-10-29：完成全部 32 项逐源审计，4 PASS / 6 FIXED / 22 SKIP；最终发布、远端安装包和 CDN 索引核对通过。

## 后续更新模板

每次推送前更新上面的“当前状态”，并按任务需要更新相关小节；可用下面的条目追加简洁记录：

```text
日期（北京时间）：
当前任务与完成状态：
本轮完成 / 关键文件：
决策及原因：
验证命令与结果 / 未验证项：
已确认的发布版本与提交 / 本轮待发布内容：
已知问题与阻塞：
下一步（没有则写“无”）：
```
