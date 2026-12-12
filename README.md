# aidoku-zh-sources

Aidoku 中文图源

## 开发协作

跨电脑接续开发前，请先阅读 [仓库协作规则](AGENTS.md) 和 [当前进度与交接](docs/HANDOFF.md)。每次推送前更新交接文档，并随本次变更一起提交。

最新可用性、不能阅读的原因及待修事项见 [全部图源健康检测](docs/SOURCE_HEALTH.md)；此前修复历史见 [图源审计与修复记录](docs/SOURCE_AUDIT.md)。

## 如何使用

点击 [添加本仓库图源](https://aidoku.app/add-source-list/?url=https%3A%2F%2Fraw.githubusercontent.com%2Fumuo%2Faidoku-zh-sources%2Fmain%2Fpublic%2Findex.min.json) 将新版图源列表添加到 Aidoku。

也可以在 App 的「设置」>「图源列表」中手动添加：

```text
https://raw.githubusercontent.com/umuo/aidoku-zh-sources/main/public/index.min.json
```

GitHub 原始地址无法访问时，可使用 [本仓库 jsDelivr 备用入口](https://aidoku.app/add-source-list/?url=https%3A%2F%2Fcdn.jsdelivr.net%2Fgh%2Fumuo%2Faidoku-zh-sources%40main%2Fpublic%2Findex.min.json)（手动地址：`https://cdn.jsdelivr.net/gh/umuo/aidoku-zh-sources@main/public/index.min.json`）。注意 CDN 与客户端缓存可能延迟显示版本；优先使用上面的原始地址，并检查订阅路径是否固定到旧提交。

> **从旧订阅升级说明**：本仓库索引及全部 24 个已发布图源均已升级为 **Aidoku 0.7+（AidokuRunner）新版格式**（索引为对象结构 `CodableSourceList`，图源 `minAppVersion` 为 `0.7.0`，不再弹出旧版列表或旧版图源提示）。如果你之前添加的是旧目录地址（以 `/public/` 结尾）或上游 `suiyuran` 订阅，请在 Aidoku 的「设置」>「图源列表」中删除旧地址并改为上面的 `index.min.json` 完整地址。

## 图源列表

- [18漫画](https://18mh.org)
- ~~[139漫画](https://139mh.com)~~
- ~~[无敌漫画](https://www.55dmh.com)~~
- [巴卡漫画](https://bakamh.com)
- [包子漫画1](https://www.baozimh.com)（Aidoku 手动完成浏览器验证后可用）
- [包子漫画2](https://baozimh.org)
- [哔哩漫画](https://www.bilimanga.net)
- ~~[动漫狂](https://www.cartoonmad.com)~~
- [拷贝漫画](https://www.mangacopy.com)
- ~~[漫画狗](https://dogemanga.com)~~
- [G站漫画](https://godamh.com)
- [瓜子漫画](https://www.guazimanhua.com)
- [顶漫画](https://www.dingmanhua.com)
- [古风漫画](https://www.gufengmh.com)
- [Hanime1.me](https://hanime1.me/comics)
- ~~[嗨皮漫画](https://m.happymh.com)~~（站点已关站，已弃用并移出索引）
- [HO5HO](https://www.ho5ho.com)
- ~~[ISEKAI](https://isekai.ch)~~
- [Komiic漫画](https://komiic.com)
- [哔咔漫画](https://manhuabika.com)
- [漫画DB](https://www.manhuadb.com)
- [漫画人](https://www.manhuaren.com)
- ~~[喵上漫画](https://www.miaoshangmanhua.cc)~~
- [漫客栈](https://www.mkzhan.com)
- [漫小肆韩漫](https://www.freexcomic.com)
- ~~[Nico](https://nicohub.cc/index?category=comic)~~
- [MYCOMIC](https://mycomic.com/cn)
- [NoyAcg](https://noy1.top)
- ~~[韩漫库](https://se8.us)~~（站点暂停，已移出索引）
- ~~[vomic漫画](http://www.vomicmh.com)~~
- [绅士漫画](https://www.wnacg.com)
- [言耽社](https://yandanshe.com)
- ~~[野蛮漫画](https://yemancomic.com)~~
- [再漫画](https://www.zaimanhua.com)
- [zero搬运网](https://zerobyw.github.io)
