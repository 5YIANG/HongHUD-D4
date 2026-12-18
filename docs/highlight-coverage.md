# 暗黑核高亮覆盖表

2026-12-12（上海）采集，基点 `8e28918`。10 份公开配装，8 职业，55 个变体。**142 个归一字段关联 22 个目标，列出 82 个游戏入口机会。** 此页冻结 01 的观察结果，后续改动在[执行清单](highlight-roadmap.md)追踪。

- [来源字段表](#来源字段表)回答网站声明了什么和传到会话后还剩什么。
- [场景覆盖表](#场景覆盖表)按编号与入口列出玩家能看到什么。同一张图可作多个入口判断的背景，未展开的行仍须补拍。
- [高亮验收表](#高亮验收表)规定何时能亮、如何判断满足和何时清除。编号代表一类判断，落到具体物品、槽位、分支和侧别时分别验收。表中的目标行为有待实现或实测。

## 采集范围

从[公开列表](https://www.d2core.com/d4/builds)选取开荒、过渡、速刷、冲层和缺项样本，优先复核 [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) 和 [25Cq](https://www.d2core.com/d4/planner?bd=25Cq)。直接下载首个链接仅得 HTTP 404 的应用壳，Chromium 匿名运行页面后两者均公开。10 份均读到 `is_public=true`、`deleted=false`，逐份切换总览、技能、巅峰、雇佣兵、战争计划、过滤器六个标签。标签存在不保证有内容，例如空过滤器仍可能显示上一页内容。逐一遍历各份公开 `data.variants`，对每份运行[原版导入器](../src/desktop/web/read_build.js)，逐变体比对返回值和[会话结构](../src/shared/build_data/mod.rs)。没有逐变体逐控件实机验收。

全批目录基址为 [74415](https://cloudstorage.d2core.com/data/d4/74415/skilltree_zhCN.json?env=prod&v=2026120301)，文件名为目录名加 `_zhCN.json?env=prod&v=2026120301`。核对 skilltree、skills、paragon、affix、aspect、uniqueItem、gem、rune、talisman、expertise、mercenary、warplan、crafting、heart、horadricPower。目录定义只用于释义，不当作作者选择。基点导入器仅使用前四类和[本地槽位与图标](../src/shared/catalog.json)，还会按需用不带查询串的地址另取 affix 和 paragon。页面的 affix 是数组，巅峰目录实际也以 URL 为键。没有证据表明将来两个地址总返回同一修订。

`var` 从 1 开始，对应 `variants[var-1]`。未见独立变体 ID。修订列为 `_updateTime` 原值，26c7 缺该字段，改列变体数组 JSON 的 SHA-256 前 16 位。〔无名〕表示源缺名。页面显示 S16 泰瑞尔之谋，渠道照录，不把 ptr 推断成玩家所在服务器。网页「灵巫」对应会话「魂灵师」。

| 配装 | 职业 | 赛季/渠道 | 修订或摘要 | 变体（链接为实际 var，按源序） |
| --- | --- | --- | --- | --- |
| [25BM](https://www.d2core.com/d4/planner?bd=25BM) | Barbarian | 16/ptr | `1797043679434` | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) 《巨人旋风》相当生猛、[25BM/2](https://www.d2core.com/d4/planner?bd=25BM&var=2) 《溶解旋风》、[25BM/3](https://www.d2core.com/d4/planner?bd=25BM&var=3) 《双重横扫》刀刀真男人、[25BM/4](https://www.d2core.com/d4/planner?bd=25BM&var=4) 《狂乱》、[25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) 开荒《旋风斩》、[25BM/6](https://www.d2core.com/d4/planner?bd=25BM&var=6) 中期《旋风斩》 |
| [25Cq](https://www.d2core.com/d4/planner?bd=25Cq) | Sorcerer | 16/ptr | `1796528933119` | [25Cq/1](https://www.d2core.com/d4/planner?bd=25Cq&var=1) 1-37级焚烧火蛇开荒、[25Cq/2](https://www.d2core.com/d4/planner?bd=25Cq&var=2) 38-70级电暴风雪开荒、[25Cq/3](https://www.d2core.com/d4/planner?bd=25Cq&var=3) 折磨1-6过渡、[25Cq/4](https://www.d2core.com/d4/planner?bd=25Cq&var=4) 折磨12电暴风雪速刷、[25Cq/5](https://www.d2core.com/d4/planner?bd=25Cq&var=5) 电球冲层 |
| [25GM](https://www.d2core.com/d4/planner?bd=25GM) | Rogue | 16/ptr | `1796578650992` | [25GM/1](https://www.d2core.com/d4/planner?bd=25GM&var=1) 【剧情阶段】暗灌刃舞、[25GM/2](https://www.d2core.com/d4/planner?bd=25GM&var=2) 【解锁巅峰】暗灌快刀 直伤、[25GM/3](https://www.d2core.com/d4/planner?bd=25GM&var=3) 【解锁巅峰】毒灌快刀 3+5、[25GM/4](https://www.d2core.com/d4/planner?bd=25GM&var=4) 【后期速刷】暗灌快刀 无嬗变130层2分、[25GM/5](https://www.d2core.com/d4/planner?bd=25GM&var=5) 【后期冲层】毒灌快刀 预期150层 |
| [25xz](https://www.d2core.com/d4/planner?bd=25xz) | Druid | 16/ptr | `1796641034333` | [25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) 狼德 - 1-70级、[25xz/2](https://www.d2core.com/d4/planner?bd=25xz&var=2) 狼德前期-无暗金阶段、[25xz/3](https://www.d2core.com/d4/planner?bd=25xz&var=3) 跳跳狼中期 -暗金阶段、[25xz/4](https://www.d2core.com/d4/planner?bd=25xz&var=4) 跳跳狼-终局阶段、[25xz/5](https://www.d2core.com/d4/planner?bd=25xz&var=5) 跳跳狼-冲层阶段 - 金色顿悟版、[25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) 其他构筑-地壳尖刺（待上线后测试）、[25xz/7](https://www.d2core.com/d4/planner?bd=25xz&var=7) 冲层阶段 5+5 钻石封印版 |
| [25At](https://www.d2core.com/d4/planner?bd=25At) | Spiritborn | 16/ptr | `1796866212486` | [25At/1](https://www.d2core.com/d4/planner?bd=25At&var=1) 凤凰涅槃·大后期速刷·急速流畅版【已更新】 P220+、[25At/2](https://www.d2core.com/d4/planner?bd=25At&var=2) 凤凰涅槃·大后期冲层·高伤害高坚韧 【施工】 P220+、[25At/3](https://www.d2core.com/d4/planner?bd=25At&var=3) 凤凰涅槃·中期过渡·无钻石之心 P180、[25At/4](https://www.d2core.com/d4/planner?bd=25At&var=4) 凤凰涅槃·早期过渡·T6-T12版、[25At/5](https://www.d2core.com/d4/planner?bd=25At&var=5) 开荒第二阶段：70级-T6过渡构建、[25At/6](https://www.d2core.com/d4/planner?bd=25At&var=6) 开荒第一阶段：1-70级 荆棘开荒、[25At/7](https://www.d2core.com/d4/planner?bd=25At&var=7) 【正式服试验版（先别抄得改）】凤凰涅槃·大后期冲层·忠诚双豹 |
| [25Ks](https://www.d2core.com/d4/planner?bd=25Ks) | Necromancer | 16/ptr | `1796825778368` | [25Ks/1](https://www.d2core.com/d4/planner?bd=25Ks&var=1) 630万坚韧40兆骷髅战士、[25Ks/2](https://www.d2core.com/d4/planner?bd=25Ks&var=2) 折磨1-12战士过渡配装、[25Ks/3](https://www.d2core.com/d4/planner?bd=25Ks&var=3) 600万坚韧50兆骷髅法师、[25Ks/4](https://www.d2core.com/d4/planner?bd=25Ks&var=4) 1-70开荒 |
| [25xA](https://www.d2core.com/d4/planner?bd=25xA) | Warlock | 16/ptr | `1796916701806` | [25xA/1](https://www.d2core.com/d4/planner?bd=25xA&var=1) 1-70级 - 魔指利爪、[25xA/2](https://www.d2core.com/d4/planner?bd=25xA&var=2) 魔爪前期-无暗金阶段、[25xA/3](https://www.d2core.com/d4/planner?bd=25xA&var=3) 魔爪中期-暗金阶段、[25xA/4](https://www.d2core.com/d4/planner?bd=25xA&var=4) 魔爪-中后期阶段、[25xA/5](https://www.d2core.com/d4/planner?bd=25xA&var=5) 魅魔符印 - 中后期阶段、[25xA/6](https://www.d2core.com/d4/planner?bd=25xA&var=6) 厄运-终局速刷用、[25xA/7](https://www.d2core.com/d4/planner?bd=25xA&var=7) 魅魔符印 -冲层阶段、[25xA/8](https://www.d2core.com/d4/planner?bd=25xA&var=8) 暗影锁链-冲层阶段 |
| [26c7](https://www.d2core.com/d4/planner?bd=26c7) | Paladin | 16/live | `969b8ff43a5253e5` | [26c7/1](https://www.d2core.com/d4/planner?bd=26c7&var=1) 〔无名〕 |
| [26b0](https://www.d2core.com/d4/planner?bd=26b0) | Sorcerer | 16/live | `1797003462217` | [26b0/1](https://www.d2core.com/d4/planner?bd=26b0&var=1) 〔无名〕、[26b0/2](https://www.d2core.com/d4/planner?bd=26b0&var=2) 开荒配置 |
| [25I3](https://www.d2core.com/d4/planner?bd=25I3) | Sorcerer | 16/ptr | `1796994236962` | [25I3/1](https://www.d2core.com/d4/planner?bd=25I3&var=1) 1-37、[25I3/2](https://www.d2core.com/d4/planner?bd=25I3&var=2) 38-70、[25I3/3](https://www.d2core.com/d4/planner?bd=25I3&var=3) 暴风雪T1-12、[25I3/4](https://www.d2core.com/d4/planner?bd=25I3&var=4) 暴风雪日常终局、[25I3/5](https://www.d2core.com/d4/planner?bd=25I3&var=5) 电球T1-12、[25I3/6](https://www.d2core.com/d4/planner?bd=25I3&var=6) 无钻石心电球终局、[25I3/7](https://www.d2core.com/d4/planner?bd=25I3&var=7) 电球日常终局、[25I3/8](https://www.d2core.com/d4/planner?bd=25I3&var=8) 电球冲层终局(完善中,勿抄)、[25I3/9](https://www.d2core.com/d4/planner?bd=25I3&var=9) 陨石术日常终局、[25I3/10](https://www.d2core.com/d4/planner?bd=25I3&var=10) 陨石术冲层终局 |

| 口径 | 已支持 | 部分支持 | 待开发 | 待取样 | 无可见对象 | 合计 |
| --- | --- | --- | --- | --- | --- | --- |
| 字段 | 0 | 16 | 51 | 4 | 71 | 142 |
| 机会 | 0 | 18 | 20 | 41 | 3 | 82 |

## 来源字段表
| 归一键 | 含义 | 样本 | 实路径与样例 | 出现次数 | 网页 · 目录 | 编号 | 导入 → 会话（基点） | 状态 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `$._id` | 内部标识 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$._id` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.owner` | 归属 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.owner` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.ownerInfo` | 作者资料 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.ownerInfo` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.owner_nick` | 昵称 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.owner_nick` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.owner_avatar` | 头像 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.owner_avatar` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.owner_verified` | 认证 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.owner_verified` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.owner_bbs_level` | 社区等级 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.owner_bbs_level` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.allow_comment` | 评论开关 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.allow_comment` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.hideInitialFollowPublication` | 发布设置 | [25Cq](https://www.d2core.com/d4/planner?bd=25Cq) | `$.hideInitialFollowPublication` = `已隐去` | 1 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.likeCount` | 点赞 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.likeCount` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.comment_count` | 评论 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.comment_count` = `已隐去` | 9 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.favCount` | 收藏 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.favCount` = `已隐去` | 8 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.view_count` | 浏览 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.view_count` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.completion` | 完成度 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.completion` = `89.7` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.score` | 评分 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.score` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.rawScore` | 原始分 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.rawScore` = `已隐去` | 9 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.hashtags` | 标签 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.hashtags` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.hashtag_ids` | 标签号 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.hashtag_ids` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.share_code` | 分享码 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.share_code` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$._createTime` | 创建时刻 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$._createTime` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.firstPublishedAt` | 首发 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.firstPublishedAt` = `已隐去` | 10 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$._interactionTime` | 互动时刻 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$._interactionTime` = `已隐去` | 9 | 页头 · 无 | A0 | 不传，非玩家状态 | 无可见对象 |
| `$.buildGuide` | 攻略块 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.buildGuide` = `已隐去` | 10 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `$.desc` | 摘要 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.desc` = `已隐去` | 10 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `$.description` | 说明 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.description` = `已隐去` | 10 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `$.video` | 视频 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.video` = `已隐去` | 7 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `$.videoData` | 视频元数据 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.videoData` = `已隐去` | 9 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `desc` | 方案说明 | [25GM/1](https://www.d2core.com/d4/planner?bd=25GM&var=1) | `desc` = `已隐去` | 15 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `video` | 方案视频 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `video` = `已隐去` | 38 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `guideSections[].id` | 章节键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `guideSections[0].id` = `variantOverview` | 143 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `guideSections[].content` | 富文本 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `guideSections[0].content` = `已隐去` | 143 | 攻略 · 无 | A0 | 不传，不解析正文或视频 | 无可见对象 |
| `$.is_public` | 公开 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.is_public` = `true` | 10 | 页头 · 无 | A1 | 仅门控或网页上下文，不入会话 | 无可见对象 |
| `$.deleted` | 已删 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.deleted` = `false` | 10 | 页头 · 无 | A1 | 仅门控或网页上下文，不入会话 | 无可见对象 |
| `$.game` | 游戏 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.game` = `d4` | 10 | 页头 · 无 | A1 | 仅门控或网页上下文，不入会话 | 无可见对象 |
| `$.char` | 职业 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.char` = `Barbarian` | 10 | 页头 · 无 | A1 | char→class，title/name 缺失回退编号 | 部分支持 |
| `$.title` | 标题 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.title` = `已隐去` | 10 | 页头 · 无 | A1 | char→class，title/name 缺失回退编号 | 部分支持 |
| `name` | 变体名 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `name` = `开荒《旋风斩》` | 53 | 页头 · 无 | A1 | char→class，title/name 缺失回退编号 | 部分支持 |
| `$.season` | 赛季 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.season` = `16` | 10 | 页头 · 无 | A1 | 未进投影，协议无此项 | 待开发 |
| `$.d4DataChannel` | 渠道 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.d4DataChannel` = `ptr` | 10 | 页头 · 无 | A1 | 未进投影，协议无此项 | 待开发 |
| `$._updateTime` | 修订 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$._updateTime` = `1797043679434` | 9 | 页头 · 无 | A1 | 未进投影，协议无此项 | 待开发 |
| `$.scene` | 空用途 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.scene` = `[]` | 5 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.scene[]` | 用途 | [25GM](https://www.d2core.com/d4/planner?bd=25GM) | `$.scene[0]` = `leveling` | 14 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.uniqueKeys` | 空暗金集 | [25GM](https://www.d2core.com/d4/planner?bd=25GM) | `$.uniqueKeys` = `[]` | 4 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.uniqueKeys[]` | 暗金摘要 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.uniqueKeys[0]` = `Helm_Unique_Barb_100` | 22 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.legendaryKeys` | 空传奇集 | [25Cq](https://www.d2core.com/d4/planner?bd=25Cq) | `$.legendaryKeys` = `[]` | 3 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.legendaryKeys[]` | 威能摘要 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.legendaryKeys[0]` = `Affix_legendary_paladin_085` | 48 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[]` | 空栏 | [26b0](https://www.d2core.com/d4/planner?bd=26b0) | `$.equipSkills[0]` = `{}` | 1 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].key` | 摘要技能 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[0].key` = `barbarian_rallying_cry` | 59 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].icon` | 图标 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[0].icon` = `3371846932` | 59 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].arsenal` | 武器分配 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[5].arsenal` = `blunt` | 56 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].arsenalOptions` | 无选项 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[0].arsenalOptions` = `null` | 55 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].arsenalOptions[]` | 备选 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[5].arsenalOptions[0]` = `auto` | 4 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].mods` | 空分支 | [25xA](https://www.d2core.com/d4/planner?bd=25xA) | `$.equipSkills[0].mods` = `[]` | 2 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].mods[]` | 修改 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[0].mods[0]` = `Booming` | 170 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `$.equipSkills[].rank` | 等级 | [25BM](https://www.d2core.com/d4/planner?bd=25BM) | `$.equipSkills[0].rank` = `10` | 59 | 页头 · 无 | A0 | 不传，根摘要不能代替当前变体 | 无可见对象 |
| `gear.#.name` | 物品或威能名 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.name` = `主宰的威能` | 530 | 总览 · aspect/uniqueItem | G1 | 槽号或 itemType→中文槽，条件保留 name | 部分支持 |
| `gear.#.itemType` | 装备部位或武器类 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.itemType` = `Helm` | 530 | 总览 · aspect/uniqueItem | G1 | 槽号或 itemType→中文槽，条件保留 name | 部分支持 |
| `gear.#.key` | 目录实体 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.key` = `Affix_legendary_generic_117` | 530 | 总览 · aspect/uniqueItem | G1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.type` | 稀有度分类 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.type` = `legendary` | 530 | 总览 · aspect/uniqueItem | G1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.core` | 作者核心 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.core` = `false` | 458 | 总览 · aspect/uniqueItem | G1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.mythic` | 神话标记 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `gear.0.mythic` = `true` | 95 | 总览 · aspect/uniqueItem | G1 | 未进投影，协议无此项 | 待开发 |
| `gear` | 无装备 | [25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) | `gear` = `{}` | 1 | 总览 · aspect/uniqueItem | G1 | 空表→无目标 | 无可见对象 |
| `gear.#.itemPower` | 物品强度 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.itemPower` = `900` | 530 | 总览 · aspect/uniqueItem | G2 | 未进投影，协议无此项 | 待开发 |
| `gear.#.quality` | 品质原值 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.quality` = `25` | 530 | 总览 · aspect/uniqueItem | G2 | 不传，需核 UI 含义 | 待取样 |
| `gear.#.mods[].name` | 词缀键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.mods[0].name` = `S04_CoreStat_Strength` | 2509 | 总览 · affix | G3 | 按键和去值标签两次去重，回火加尾缀，失配仅计数 | 部分支持 |
| `gear.#.mods[].value` | 目标原值 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.mods[0].value` = `121` | 2509 | 总览 · affix | G3 | 未进投影，协议无此项 | 待开发 |
| `gear.#.mods[].greater` | 强效标志 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.2.mods[0].greater` = `true` | 819 | 总览 · affix | G3 | 未进投影，协议无此项 | 待开发 |
| `gear.#.mods[].critLevel` | 强化级 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.mods[3].critLevel` = `1` | 356 | 总览 · affix | G3 | 未进投影，协议无此项 | 待开发 |
| `gear.#.mods` | 无自选词缀 | [25Cq/1](https://www.d2core.com/d4/planner?bd=25Cq&var=1) | `gear.0.mods` = `[]` | 29 | 总览 · affix | G3 | 空数组不生成标签 | 无可见对象 |
| `gear.#.aspectType` | 威能类 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.aspectType` = `Defensive` | 520 | 总览 · aspect | G4 | 未进投影，协议无此项 | 待开发 |
| `gear.#.transfiguredAspect` | 嬗变威能键 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `gear.8.transfiguredAspect` = `Affix_legendary_barb_014_x2` | 512 | 总览 · aspect | G4 | 未进投影，协议无此项 | 待开发 |
| `gear.#.transfiguredAspectName` | 嬗变名 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `gear.8.transfiguredAspectName` = `破地者的威能` | 512 | 总览 · aspect | G4 | 未进投影，协议无此项 | 待开发 |
| `gear.#.transfiguredAspectType` | 嬗变类 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `gear.8.transfiguredAspectType` = `Utility` | 512 | 总览 · aspect | G4 | 未进投影，协议无此项 | 待开发 |
| `gear.#.horadric.key` | 装备附加键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.horadric.key` = `Talisman_SealAffix_Set_Barbarian_01_MaxFury` | 179 | 总览 · talisman | G5 | 未进投影，协议无此项 | 待开发 |
| `gear.#.horadric.rolls[]` | 附加取值 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.horadric.rolls[0]` = `1` | 179 | 总览 · talisman | G5 | 未进投影，协议无此项 | 待开发 |
| `charms[].horadric.key` | 护身符附加键 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `charms[5].horadric.key` = `HellfireTorch_Barb_02_IQM` | 14 | 总览 · talisman | G5 | 未进投影，协议无此项 | 待开发 |
| `charms[].horadric.rolls[]` | 附加取值 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `charms[5].horadric.rolls[0]` = `1` | 14 | 总览 · talisman | G5 | 未进投影，协议无此项 | 待开发 |
| `gear.#.sockets[].key` | 插入物键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.sockets[0].key` = `Rune_Condition_CastRepeatSkill` | 561 | 总览 · gem/rune | R1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.sockets[].type` | 宝石或符文 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.sockets[0].type` = `rune` | 561 | 总览 · gem/rune | R1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.sockets[].icon` | 图标 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.0.sockets[0].icon` = `3128664768` | 561 | 总览 · gem/rune | R1 | 未进投影，协议无此项 | 待开发 |
| `gear.#.sockets` | 未配置 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `gear.2.sockets` = `[]` | 151 | 总览 · gem/rune | R1 | 空数组不说明槽容量 | 无可见对象 |
| `charms[].icon` | 图标 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].icon` = `4135638241` | 318 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].itemPower` | 强度 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].itemPower` = `900` | 318 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].itemQuality` | 品质类型 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].itemQuality` = `Legendary` | 318 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].key` | 封印或神符键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].key` = `Talisman_Seal_Ancestral` | 318 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].mods[].greater` | 强效 | [25xz/5](https://www.d2core.com/d4/planner?bd=25xz&var=5) | `charms[2].mods[0].greater` = `true` | 3 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].mods[].name` | 词缀键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[1].mods[0].name` = `Talisman_Charm_Resistance_Single_Fire` | 346 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].mods[].value` | 词缀原值 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[1].mods[0].value` = `2800` | 346 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].mythic` | 神话标记 | [25BM/1](https://www.d2core.com/d4/planner?bd=25BM&var=1) | `charms[4].mythic` = `true` | 17 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].type` | 槽类 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].type` = `HoradricSeal` | 318 | 总览 · talisman | R2 | 未进投影，协议无此项 | 待开发 |
| `charms[].quality` | 品质原值 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].quality` = `0` | 318 | 总览 · talisman | R2 | 不传，样本仅有 0 | 待取样 |
| `charms[]` | 空占位 | [25Cq/1](https://www.d2core.com/d4/planner?bd=25Cq&var=1) | `charms[0]` = `{}` | 67 | 总览 · talisman | R2 | 空配置不推导槽或属性 | 无可见对象 |
| `charms[].mods` | 无自选词缀 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `charms[0].mods` = `[]` | 108 | 总览 · talisman | R2 | 空配置不推导槽或属性 | 无可见对象 |
| `skill.#` | 技能或分支投入 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `skill.184600` = `4` | 2507 | 技能 · skilltree/skills | K1 | 正整数匹配 reward.id/mod→节点、点数；丢原键，失配计数 | 部分支持 |
| `skill` | 无技能 | [25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) | `skill` = `{}` | 1 | 技能 · skills | K1 | 空表不生成节点 | 无可见对象 |
| `skillOrder[].id` | 步骤技能 | [25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) | `skillOrder[0].id` = `439581` | 131 | 技能 · skills | K2 | 未进投影，协议无此项 | 待开发 |
| `skillOrder[].rank` | 步骤等级 | [25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) | `skillOrder[0].rank` = `1` | 131 | 技能 · skills | K2 | 未进投影，协议无此项 | 待开发 |
| `skillOrder[].remove` | 移除标志 | [25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) | `skillOrder[3].remove` = `true` | 21 | 技能 · skills | K2 | 未进投影，协议无此项 | 待开发 |
| `skillOrder` | 空顺序 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `skillOrder` = `null` | 53 | 技能 · skills | K2 | 无顺序不推定 | 无可见对象 |
| `equipSkills[].key` | 栏位技能 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[0].key` = `barbarian_rallying_cry` | 322 | 技能 · skills | K3 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[].icon` | 图标 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[0].icon` = `3371846932` | 322 | 技能 · skills | K3 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[].mods[]` | 调整项 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[0].mods[0]` = `Booming` | 889 | 技能 · skills | K3 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[].rank` | 技能级 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[0].rank` = `15` | 322 | 技能 · skills | K3 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[]` | 空栏 | [25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) | `equipSkills[0]` = `{}` | 8 | 技能 · skills | K3 | 空栏或空调整无目标 | 无可见对象 |
| `equipSkills[].mods` | 无调整 | [25At/4](https://www.d2core.com/d4/planner?bd=25At&var=4) | `equipSkills[0].mods` = `[]` | 23 | 技能 · skills | K3 | 空栏或空调整无目标 | 无可见对象 |
| `expertise[]` | 专精键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `expertise[0]` = `Barbarian_WeaponExpertise_2HPolearm` | 88 | 技能 · expertise/skills | C1 | 未进投影，协议无此项 | 待开发 |
| `expertise[][]` | 分组恩惠 | [25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) | `expertise[0][0]` = `Druid_Passive_Deer_02` | 30 | 技能 · expertise/skills | C1 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[].arsenal` | 武器分配 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[4].arsenal` = `dual` | 307 | 技能 · expertise/skills | C1 | 未进投影，协议无此项 | 待开发 |
| `equipSkills[].arsenalOptions[]` | 可选武器 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[4].arsenalOptions[0]` = `auto` | 26 | 技能 · expertise/skills | C1 | 未进投影，协议无此项 | 待开发 |
| `expertise` | 空专精 | [25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) | `expertise` = `[]` | 1 | 技能 · skills | C1 | 无分配证据 | 无可见对象 |
| `equipSkills[].arsenalOptions` | 空备选 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `equipSkills[0].arsenalOptions` = `null` | 299 | 技能 · skills | C1 | 无分配证据 | 无可见对象 |
| `paragon.#.index` | 盘序 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.index` = `0` | 233 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.parent` | 父盘 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_02.parent` = `Paragon_Barb_00` | 178 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.rotate` | 旋转 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.rotate` = `0` | 233 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.x` | 横位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.x` = `0` | 233 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.y` | 纵位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.y` = `0` | 233 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.deleted` | 删除标志 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.deleted` = `false` | 58 | 巅峰 · paragon | P1 | 盘键→id，index 排序，rotate 取模，位置与 parent 推 connection，已删跳过 | 部分支持 |
| `paragon.#.data[]` | 点选格 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.data[0]` = `14_10_StartNodeBarb` | 11984 | 巅峰 · paragon | P2 | 校验格键去重→坐标，坏格降级拓扑 | 部分支持 |
| `paragon.#.glyph.#` | 雕文键 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.glyph.6_10_Generic_Socket` = `ParagonGlyph_016` | 194 | 巅峰 · paragon | P3 | 插槽→cell，雕文→name，等级随有效雕文→rank | 部分支持 |
| `paragon.#.glyphRank.#` | 目标等级 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `paragon.Paragon_Barb_00.glyphRank.6_10_Generic_Socket` = `150` | 197 | 巅峰 · paragon | P3 | 插槽→cell，雕文→name，等级随有效雕文→rank | 部分支持 |
| `paragon.#.data` | 空盘 | [26b0/2](https://www.d2core.com/d4/planner?bd=26b0&var=2) | `paragon.Paragon_Sorc_02.data` = `[]` | 3 | 巅峰 · paragon | P2 | 不生成格 | 无可见对象 |
| `paragon.#.glyph` | 空雕文 | [26b0/2](https://www.d2core.com/d4/planner?bd=26b0&var=2) | `paragon.Paragon_Sorc_02.glyph` = `{}` | 3 | 巅峰 · paragon | P3 | 无雕文不推测 | 无可见对象 |
| `mercenary.primary` | 主佣兵 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `mercenary.primary` = `Mercenary_ShieldBearer` | 52 | 雇佣兵 · mercenary | M1 | 未进投影，协议无此项 | 待开发 |
| `mercenary.spentMap.#` | 技能点 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `mercenary.spentMap.NPC_Mercenary_ShieldBearer_Bastion` = `1` | 260 | 雇佣兵 · mercenary | M1 | 未进投影，协议无此项 | 待开发 |
| `mercenary.reinforcement` | 援兵 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `mercenary.reinforcement` = `Mercenary_BerserkerCrone` | 52 | 雇佣兵 · mercenary | M2 | 未进投影，协议无此项 | 待开发 |
| `mercenary.skill` | 支援技能 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `mercenary.skill` = `Mercenary_BerserkerCrone_Bloodthirst` | 52 | 雇佣兵 · mercenary | M2 | 未进投影，协议无此项 | 待开发 |
| `mercenary.opportunity` | 支援时机 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `mercenary.opportunity` = `Opportunity_Cast_When_Available` | 52 | 雇佣兵 · mercenary | M2 | 未进投影，协议无此项 | 待开发 |
| `mercenary` | 空配置 | [25xz/6](https://www.d2core.com/d4/planner?bd=25xz&var=6) | `mercenary` = `{}` | 3 | 雇佣兵 · mercenary | M1 | 无佣兵不提示 | 无可见对象 |
| `warplan.#.#` | 分支内节点点数含赛季 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `warplan.Warplans_BossLair.549` = `1` | 2107 | 战争计划 · warplan | W1 | 未进投影，协议无此项 | 待开发 |
| `warplan` | 空配置 | [25BM/4](https://www.d2core.com/d4/planner?bd=25BM&var=4) | `warplan` = `{}` | 18 | 战争计划 · warplan | W1 | 空表无计划 | 无可见对象 |
| `filters[].config` | 编码配置 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `filters[0].config` = `已隐去` | 24 | 过滤器 · 无 | F1 | 未进投影，协议无此项 | 待开发 |
| `filters[].description` | 说明 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `filters[0].description` = `已隐去` | 24 | 过滤器 · 无 | F1 | 未进投影，协议无此项 | 待开发 |
| `filters[].title` | 名称 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `filters[0].title` = `1.开荒` | 24 | 过滤器 · 无 | F1 | 未进投影，协议无此项 | 待开发 |
| `filters` | 空过滤器 | [25Cq/1](https://www.d2core.com/d4/planner?bd=25Cq&var=1) | `filters` = `[]` | 32 | 过滤器 · 无 | F1 | 无配置不推断 | 无可见对象 |
| `elixirs` | 消耗品 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `elixirs` = `[]` | 55 | 总览 · 未明 | D1 | 仅见空数组，待找非空 | 待取样 |
| `seasonpower[].key` | 残留或赛季选择 | [25GM/2](https://www.d2core.com/d4/planner?bd=25GM&var=2) | `seasonpower[0].key` = `S15_TriadB_Power_001` | 8 | 总览 · 未明 | S1 | 不传，S15 前缀待查 | 待取样 |
| `seasonpower` | 空数组 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `seasonpower` = `[]` | 47 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |
| `seasonPower` | 空对象 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `seasonPower` = `{}` | 55 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |
| `bossPower` | 首领占位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `bossPower` = `{}` | 55 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |
| `construct` | 构造占位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `construct` = `{}` | 55 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |
| `pact[]` | 契约占位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `pact[0]` = `{}` | 275 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |
| `witch` | 巫术占位 | [25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) | `witch` = `{}` | 55 | 标签未见 · 未明 | S1 | 仅空壳，不能据此声明玩法 | 无可见对象 |

## 场景覆盖表
| 编号 | 入口 | 动作 | 定位与证据 | 画面或缺口 | 状态 |
| --- | --- | --- | --- | --- | --- |
| A0 | 游戏外 · 网页 | 查作者或说明 | 不可观察 · 无游戏对象 | 仅网页 | 无可见对象 |
| A1 | 选择角色 · 职业 | 切换角色 | 仅候选 · 职业与当前方案 | scene.rs 源码，缺切号帧 | 部分支持 |
| G1 | 地面 · 掉落名 | 拾取前查看 | 仅候选 · 名称 | 缺图 | 待取样 |
| G1 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 部分支持 |
| G2 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 待开发 |
| G3 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 部分支持 |
| G4 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 部分支持 |
| G5 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 待开发 |
| R1 | 角色 · 已装备 | 悬停头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [25cq-helm.png](../test/fixtures/25cq-helm.png) | 待开发 |
| G1 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 部分支持 |
| G2 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 待开发 |
| G3 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 部分支持 |
| G4 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 待开发 |
| G5 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 待开发 |
| R1 | 背包 · 比较 | 手柄选头盔 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 待开发 |
| G1 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 部分支持 |
| G2 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 待开发 |
| G3 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 部分支持 |
| G4 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 待开发 |
| G5 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 待开发 |
| R1 | 仓库 · 比较 | 手柄选存物 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [controller-stash.jpg](../test/fixtures/controller-stash.jpg) | 待开发 |
| G1 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 部分支持 |
| G2 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 待开发 |
| G3 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 部分支持 |
| G4 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 待开发 |
| G5 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 待开发 |
| R1 | 铁匠 · 比较 | 悬停胸甲 | 需悬停或聚焦 · 卡标题、强度、属性、威能、套装或插槽，仅核可见行 | [blacksmith-compare.jpg](../test/fixtures/blacksmith-compare.jpg) | 待开发 |
| G1 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| G2 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| G3 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| G4 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| G5 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| R1 | 商店 · 待购 | 查看物品 | 需悬停 · 商品卡 | 缺图 | 待取样 |
| G1 | 铁匠 · 批量分解 | 停在菜单 | 不可观察 · 只有菜单，无单件证据 | [blacksmith-salvage.png](../test/fixtures/blacksmith-salvage.png) | 无可见对象 |
| G3 | 铁匠 · 批量分解 | 停在菜单 | 不可观察 · 只有菜单，无单件证据 | [blacksmith-salvage.png](../test/fixtures/blacksmith-salvage.png) | 无可见对象 |
| G3 | 铁匠 · 回火 | 查看制作池 | 仅候选 · 配方和可出现属性 | 缺图 | 待取样 |
| G3 | 铁匠 · 强化 | 预览强化 | 仅候选 · 预览增量和原值 | 缺图 | 待取样 |
| G2 | 铁匠 · 强化 | 预览强化 | 仅候选 · 预览增量和原值 | 缺图 | 待取样 |
| G3 | 秘术师 · 附魔 | 预览替换 | 仅候选 · 互斥词条及范围 | 缺图 | 待取样 |
| G4 | 秘术师 · 威能目录 | 筛选条目 | 直接定位 · 名称和等级 | 缺图 | 待取样 |
| G4 | 秘术师 · 铭刻 | 预览目标 | 仅候选 · 部位限制和结果 | 缺图 | 待取样 |
| G4 | 角色 · 裤子长文 | 悬停裤子 | 需悬停 · 标题及效果段 | [25cq-pants.png](../test/fixtures/25cq-pants.png) | 部分支持 |
| G5 | 护身符 · 封印与神符 | 查看嵌入和件数 | 需悬停 · 槽、套装及激活条件 | 缺图 | 待取样 |
| R2 | 护身符 · 封印与神符 | 查看嵌入和件数 | 需悬停 · 槽、套装及激活条件 | 缺图 | 待取样 |
| R1 | 背包 · 分类列表 | 选择同图物品 | 需悬停 · 名称、类别及数量 | 缺图 | 待取样 |
| R2 | 背包 · 分类列表 | 选择同图物品 | 需悬停 · 名称、类别及数量 | 缺图 | 待取样 |
| D1 | 背包 · 分类列表 | 选择同图物品 | 需悬停 · 名称、类别及数量 | 缺图 | 待取样 |
| R1 | 仓库 · 分类列表 | 移入列表 | 需悬停 · 名称和类型 | 缺图 | 待取样 |
| R2 | 仓库 · 分类列表 | 移入列表 | 需悬停 · 名称和类型 | 缺图 | 待取样 |
| D1 | 仓库 · 分类列表 | 移入列表 | 需悬停 · 名称和类型 | 缺图 | 待取样 |
| R1 | 珠宝匠 · 镶嵌 | 查看孔位 | 仅候选 · 物品与兼容孔位 | 缺图 | 待取样 |
| R1 | 角色 · 已装组合 | 聚焦头盔左卡 | 需悬停 · 触发与效果、右侧空孔 | [controller-inventory.jpg](../test/fixtures/controller-inventory.jpg) | 待开发 |
| K1 | 技能树 · 侧栏 | 定位分支 | 直接定位 · 节点图形，等级需展开 | [skill-pair-panel.webp](../test/fixtures/skill-pair-panel.webp) | 部分支持 |
| K2 | 技能树 · 侧栏 | 定位分支 | 直接定位 · 节点图形，等级需展开 | [skill-pair-panel.webp](../test/fixtures/skill-pair-panel.webp) | 待开发 |
| K1 | 技能树 · 全屏 | 缩放后复位 | 直接定位 · 节点邻域 | [skill-pair-full.webp](../test/fixtures/skill-pair-full.webp) | 部分支持 |
| K2 | 技能树 · 全屏 | 缩放后复位 | 直接定位 · 节点邻域 | [skill-pair-full.webp](../test/fixtures/skill-pair-full.webp) | 待开发 |
| K1 | 技能树 · 未学 | 查看边缘 | 仅候选 · 单个裁片 | [lunging-unlearned.png](../test/fixtures/lunging-unlearned.png) | 部分支持 |
| K3 | 战斗 · 技能栏 | 观察已装图标 | 仅候选 · 底栏局部 | [25cq-pants.png](../test/fixtures/25cq-pants.png) | 待开发 |
| K3 | 技能 · 分配 | 展开栏位 | 需悬停 · 已绑技能与武器 | 缺图 | 待取样 |
| C1 | 技能 · 分配 | 展开栏位 | 需悬停 · 已绑技能与武器 | 缺图 | 待取样 |
| C1 | 职业 · 野蛮人 | 查看长柄专精与逐招武器 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 德鲁伊 | 查看恩惠组与双选 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 死灵法师 | 查看仆从升级与牺牲 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 游侠 | 查看专精互斥 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 巫师 | 查看双附魔位 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 魂灵师 | 查看主副灵 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 圣骑士 | 查看誓言 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| C1 | 职业 · 术士 | 查看主选与子选 | 需悬停 · 已选标识与锁定状态 | 缺图 | 待取样 |
| M1 | 佣兵 · 雇用 | 选择主佣兵 | 直接定位 · 人选和锁 | 缺图 | 待取样 |
| M1 | 佣兵 · 技能树 | 展开分支 | 需悬停 · 节点与点数 | 缺图 | 待取样 |
| M2 | 佣兵 · 援兵 | 查看触发时机 | 需悬停 · 援兵、技能与条件 | 缺图 | 待取样 |
| P1 | 巅峰 · 附接 | 选择候选盘 | 仅候选 · 名称、方向和门 | 仅代码，缺图 | 部分支持 |
| P1 | 巅峰 · 已装盘 | 拖动缩放 | 直接定位 · 格、门、雕文槽 | 仅代码，缺图 | 部分支持 |
| P2 | 巅峰 · 已装盘 | 拖动缩放 | 直接定位 · 格、门、雕文槽 | 仅代码，缺图 | 部分支持 |
| P3 | 巅峰 · 已装盘 | 拖动缩放 | 直接定位 · 格、门、雕文槽 | 仅代码，缺图 | 部分支持 |
| P3 | 巅峰 · 雕文列表 | 查看等级 | 需悬停 · 名称和当前级 | 缺图 | 待取样 |
| W1 | 战争计划 · 幽暗之城 | 打开活动树 | 直接定位 · 分支图、0/7 和可用点，现判 Idle | [war-plans.png](../test/fixtures/war-plans.png) | 待开发 |
| W1 | 战争计划 · 节点 | 聚焦节点 | 需悬停 · 节点名、等级、前置 | 缺图 | 待取样 |
| W1 | 战争计划 · 泰瑞尔的恩惠 | 打开赛季分支 | 需悬停 · 赛季节点与进度 | 缺图 | 待取样 |
| F1 | 过滤器 · 列表 | 检查导入项 | 仅候选 · 名称与规则 | 缺图 | 待取样 |
| S1 | 赛季 · 专属页待查 | 切赛季 | 不可观察 · 未确认 S15 键在 S16 有对象 | 缺图 | 待取样 |
| D1 | 战斗 · 增益区 | 查看状态 | 需悬停 · 名称与剩余时间 | 缺图 | 待取样 |

## 高亮验收表
| 编号 · 验收 | 范围 | 对象 | 命中 | 已满足与未知 | 撤销 | 干扰 | 预期 | 步骤 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A0 | 全职业 · S16 | 站内摘要 | 元数据或空对象 | 无玩家判据 | 关页、换方案或离站 | 根技能与本套不同 | 不生成游戏标记 | 03 |
| A1 | 全职业 · S16 | 职业上下文 | 职业、赛季和变体均相符 | 仅当前选择，赛季不明则未知 | 关页、换方案或换号 | 同名变体 | 不一致撤销全套 | 03–04 |
| G1 | 全职业 · S16 | 名称、部位 | 键与槽相合，地面仅同名 | 已装身份明确才满足，武器侧不明待查 | 关页、换方案或换物 | 同名前缀或双戒 | 区分核心、候选与已装 | 08 |
| G2 | 全职业 · S16 | 物品强度、品质行 | 强度标签旁读到值 | 显示实值与目标，不擅定最低值 | 关页、换方案或换卡 | 护甲数字 | 独立标强度 | 08 |
| G3 | 全职业 · S16 | 固有、自选、回火各行 | 同槽逐行匹配类型、键、单位 | 条件和值齐才判，缺范围或回火图标未知 | 关页、换方案或换侧 | 损失行与同名护甲 | 各行至多消费一次，制作只提示候选 | 08 |
| G4 | 全职业 · S16 | 威能标题和效果 | 同键、部位及完整段落 | 嬗变与原威能分验，缺尾行未知 | 关页、换方案或滚出 | 同前缀和星号 | 范围与代价分开，不认作词缀 | 08 |
| G5 | 全职业 · S16 | 附加效果与套装计数 | 套装键、件数及神符证据 | 实际激活需状态可见，仅预览未知 | 关页、换方案或拆件 | 攻略加计数 | 分别标阈值、件数和生效 | 08–09 |
| R1 | 全职业 · S16 | 孔位与组合 | 同装备核对类型、条件符文及效果符文 | 两枚对应才配对，单枚仅部分 | 关页、换方案或拔出 | 同图异名或错槽 | 宝石单列，组合不推断已触发 | 09 |
| R2 | 全职业 · S16 | 封印及神符槽 | 类型、键、位置和词缀 | 已装可核，空位或遮挡未知 | 关页、换方案或换封印 | 装备护符 | 独立核对实体及套装 | 09 |
| K1 | 全职业 · S16 | 节点与点数 | 树锚、技能和分支一致 | 实读点数相符才满足，图标不证明已学 | 关页、换方案或洗点 | 同名分支 | 标目标点与差额或未知 | 12 |
| K2 | 德鲁伊样本 · S16 | 顺序步骤 | 显式数组且前态匹配 | 核对撤点和等级，无顺序不推 | 关页、换方案或进度变动 | 最终点表 | 仅显示已证实的下一步 | 12 |
| K3 | 全职业 · S16 | 技能栏槽 | 绑定键和位置相符 | 已学未装不算，遮挡未知 | 关页、换方案或换栏 | 冷却覆盖 | 提示槽位差异 | 12 |
| C1 | 全职业 · S16 | 职业选择或武器位 | 职业、分组、位置与键相符 | 已选且可见才算，待解锁单列 | 关页、换方案或改专精 | 备选与已选混淆 | 按职业核对每槽，禁止跨职业复用 | 10 |
| P1 | 全职业 · S16 | 盘序、门与方向 | 父子门和旋转对应 | 已接且拓扑完整，缺盘未知 | 关页、换方案或卸盘 | 相邻未连接 | 标方向与接门 | 12 |
| P2 | 全职业 · S16 | 盘内节点 | 盘、旋转及原始格一致 | 已点需状态，遮挡未知 | 关页、换方案或拖动失锁 | 相似邻格 | 只标唯一格 | 12 |
| P3 | 全职业 · S16 | 插槽和雕文 | 槽位、雕文与等级对应 | 当前级另读，攻略等级不作实值 | 关页、换方案或替换 | 同图或失效等级 | 标目标和可证差额 | 12 |
| M1 | 全职业 · S16 | 主佣兵、技能树 | 人选与分支键匹配 | 已雇且节点已点，锁定另列 | 关页、换方案或换人 | 援兵同名 | 分别标人选和节点 | 11 |
| M2 | 全职业 · S16 | 援兵三项 | 人选、技能、时机一致 | 任一缺证未知 | 关页、换方案或换人 | 同技能不同触发 | 分项提示 | 11 |
| W1 | 全职业 · S16 | 分支内节点 | 活动键、节点 ID、连线一致 | 读实点比较目标，锁定和剩余点另列 | 关页、换方案或换分支 | 跨树同号 | 标差额，无步骤不指下一点 | 07、14 |
| F1 | 全职业 · S16 | 筛选规则 | 版本和解码语义可信 | 仅同名未知 | 关页、换方案或改规则 | 复制码相似 | 不自动导入或推断拾取 | 14 |
| D1 | 全职业 · S16 | 消耗品与增益 | 先有非空配置再核类型 | 持有不代表生效，时长未知不提醒 | 关页、换方案或过期 | 相似图标 | 本批不生成目标 | 11 |
| S1 | 全职业 · S16 | 赛季专属对象 | 先核渠道及当季目录 | 残留键归属未知 | 关页、换方案或赛季变更 | 历史键 | 隔离待查，不提示已激活 | 14 |

## 复算和边界

运行 `node test/integration/check-highlight-coverage.cjs`。按字段键、编号与入口分别去重，检查链接、图片路径、表宽、分类、五项合计、编号三表互通和无重复。2026-12-12 通过，孤立、重复和未分类均为 0。可选联网复核使用 Node 24、playwright-core 1.58.2 和同版本 Chromium，在能解析此依赖的环境运行 `node test/integration/check-highlight-coverage.cjs --live`。只读取公开页面，不写入缓存。源修订、名称、目录基址、键集合或次数漂移时需人工重采，不用新内容覆盖历史验收答案。

- 来源按配装数据对象计，`$.` 表示根，其余从样本变体起算。`variants` 容器由链接标识，`[]` 汇合所有下标，`#` 汇合槽、技能、盘、插槽、佣兵技能、活动和节点键。空容器或 null 记在所在路径，非空对象展开到叶；同一路径的空值与实值共享一行。根作者资料、发布统计、标签、视频和攻略块为不透明字段，不展开个人信息和正文。词条出现次数包括重复、零值和已删除盘的原记录。没有把页面状态、目录内部字段或数据请求外壳算入玩家配装。
- 已支持要求整条判断有证据。能画目标但不读实际值、只识图或仅保留部分语义记部分支持。确认有对象且缺实现记待开发，入口、含义或正例未核记待取样。元数据、空配置或页面上没有单件对象记无可见对象。没有一类通过全链路验收。基点 [scene.rs](../src/overlay/src/scene.rs) 只区分选择角色、装备、技能树、巅峰、空闲与未知，分不清表中全部入口。
- [装备回放](../src/overlay/src/equipment_replay.rs) 与[识别测试](../src/overlay/src/main.rs)按历史标签验收。基点 `node --test test/desktop/read_build.test.cjs` 2 通过，`cargo test --offline --locked --release --manifest-path src/overlay/Cargo.toml` 99 通过、7 忽略。另带打包 ORT 运行 `equipment_replay::both_25cq_screens_highlight_matching_affixes -- --ignored --exact --nocapture` 通过。默认测试里的 25BM 为合成输入。

## 从画面反查来源

1. **G1–G5、R1、R2**。[25BM/5](https://www.d2core.com/d4/planner?bd=25BM&var=5) 的 `gear.0` 为 Helm、900、`Affix_legendary_generic_117`。力量 121、护甲 1225、生命 1450、全抗 400、回火护甲 2000 只剩五个标签。按[装备样例](equipment-highlight-todo.md)分别验强度、套装、威能、组合。目录给出总护甲 100–150% 与闪避冷却代价 100%。附加键 `Talisman_SealAffix_Set_Barbarian_01_MaxFury` 指向 `Talisman_Barb_01`，条件值 2，网页显示两枚对应神符和装备加计 1。样例的 +11% 和至少一枚神符仍需实卡核验，不能把 rolls[0]=1 读成 1%。两个孔的 `Rune_Condition_CastRepeatSkill` 和 `Rune_Effect_CritBuff` 对应策尔、加尔。目录证实施放 5 技能、疲惫 3 秒、暴击 +2% 持续 5 秒上限 10% 及溢出，1 秒冷却不能证明触发次数。[手柄背包](../test/fixtures/controller-inventory.jpg)仅作不同组合和右侧空孔反例，仍缺这顶头盔实卡。
2. **G1、G3、G4**。[25Cq/4](https://www.d2core.com/d4/planner?bd=25Cq&var=4) 的 `gear.0` 路西昂之冠目标 900，[已装头盔](../test/fixtures/25cq-helm.png) 为 850。历史回放命中智力、生命上限和资源消耗减免三行，生命回复是干扰。新源多出回火生命。[已装裤子](../test/fixtures/25cq-pants.png) 的汹涌风暴段在旧回放命中，当前 `gear.3` 为法师领主，不能沿用段落答案。[铁匠](../test/fixtures/blacksmith-compare.jpg)左已装右悬停，损失行不算右卡属性。[仓库](../test/fixtures/controller-stash.jpg)左存物右已装，不能写死方向。批量菜单不提供可分解意见。
3. **K1、K2、P1**。25BM/5 突刺打击主节点 487 目标 1/15，同名分支 653、655、417。对照[技能侧栏](../test/fixtures/skill-pair-panel.webp)和[全屏](../test/fixtures/skill-pair-full.webp)检查定位，图中不能证明人物实点。仓库 `data/build_25BM.json` 仅五套，开荒旋风排第 1，本机历史缓存排第 2，线上排第 5。[25xz/1](https://www.d2core.com/d4/planner?bd=25xz&var=1) 有 131 步和 21 次移除，25BM/5 无顺序。[26b0/2](https://www.d2core.com/d4/planner?bd=26b0&var=2) 的 01 盘仍指向已删 08，保留两盘 46 格但不可画接门。
4. **W1**。25BM/5 的 550 在巢穴首领、地狱狂潮和梦魇地下城分别指炼狱欺诈、地狱奖赏、无畏信念。[幽暗之城实图](../test/fixtures/war-plans.png)显示 0/7，需另核该分支的 549、551、560、562、563、692、712。泰瑞尔的恩惠的 816 为胜利的收获，目标 25。无加点顺序，不给下一点。
5. **C1、R2**。[25At/3](https://www.d2core.com/d4/planner?bd=25At&var=3) 的装备护符 `gear.8.key=Amulet_Unique_Spiritborn_100` 与 [25At/1](https://www.d2core.com/d4/planner?bd=25At&var=1) 的护身符 `charms[4].key=Talisman_Charm_Unique_Amulet_Unique_Spiritborn_100` 同名「太阳鸟颈饰」。前者走装备槽，后者走神符面板。两者都缺同名对照实图。

## 数量核验与补样

- 54 套含装备与技能，25xz/6 两者皆空。530 件导成 514 件，25Cq/1、/2 各丢 8 件无自选词缀、非武器、名称非威能的物品。340 件传奇中 330 能解析威能，余 10 个通用数字键。2509 条 mods 有 129 个不同原键，25GM/2、/4 槽 13 的 `S10_Lucky_Hit_Resource_Flat` 两次未解析，25GM/4、/5 槽 8 各将 `X2_SkillRankBonus_AllSkills` 和 `X2_Transfiguration_SkillRankBonus_AllSkills` 并为一条，余 2505 标签含 480 回火。03 保留原键、槽与来源版本，08 补制作池、固有行和实际数值。
- 技能 2507 项去掉 863 零值，1644 个点选节点共 4418 点，未匹配 0。巅峰 233 盘减 3 已删，投影 11984 格、194 雕文、174 连接，54 套拓扑完整。12 补真实附接、旋转、雕文等级、技能栏 330 槽中 322 个非空项的映射。
- 09 补 375 宝石、186 符文、179 个装备附加和 385 个护身符槽（48 封印、270 神符、67 空）的插拔与锁定。10 的八职业来源齐全，专属面板实机均缺。按各自首套补野蛮人长柄与多武器、巫师焚烧与寒冰甲、游侠 T1_N1、德鲁伊狼组双选、魂灵师 eagle_sun/moon、死灵法师仆从升级与钢铁傀儡牺牲、术士 Mastermind/B、圣骑士 Zealot，不能由数组顺序推断优先级。
- 07 的 37 套非空计划有 295 分支实例、2107 节点记录、3829 点。9 分支下共 120 个不同节点对，裸 ID 仅 75 种。30 套有当季分支共 520 条、2086 点。14 单查小写 seasonpower 的 8 套 S15_Triad 键（25GM/2–5、25xA/1–4），本批目录未解析。大写 seasonPower 全空。
- **候选待查，未计入已观察玩法**。11 找非空消耗品、同图异物与增益倒计时，55 套 elixirs 全空。52 套有佣兵结构，补主选、援兵、未解锁及空配置。历史契约、构造、巫术、首领能力仅有空键。主动到期提醒、过滤器解码、制作备选、必选阈值、额外职业与未声明的路线须另找证据。地面、商店、附魔、威能目录和镶嵌各缺一组正负例。
- 下一步 02 冻结独立于调参的事件与截图，先复跑历史单卡和两侧标注，再采当前实机。不能用历史成功首卡耗时代表整次比较。
