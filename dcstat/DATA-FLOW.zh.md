# 数据流（评审副本）

本文说明该服务读什么、存什么、存多久、对外提供什么，与 fork 的固定评审版本配套。唯一的第三方输入是 WFSim 的公开贡献者 feed。

## 1. 数据来源

| 来源 | 读取内容 | 频率 | 说明 |
| --- | --- | --- | --- |
| `https://cdn.wfsim.app/stats/contributors.json` | 公开榜单：按天轮换的 `key`、可选 `name`、可选 `profile`、`points`、`week`、`recent` | 每个采样周期一次（默认 1 小时） | 在榜上显示名字就是同意公开统计（WFSim #46 最终口径），具名行进个人记录；匿名行只计入合计，不落个人轨迹。服务从不向 WFSim 索取任何非公开数据 |
| 引擎版本接口（`wfsim.app/release.json`、simfleet releases） | 仅版本标记 | 默认关闭（`engineEnabled: false`、`DC_ENGINE_ENABLED=0` 或 `enginePollMs: 0`）；启用时每 5 分钟 | 仅为独立版保留；官方页 `https://stats.wfsim.app` 不展示引擎标记 |

feed 为某行发布 `name` 时，该行才算**公开**。只有 `profile` 没有名字的行按匿名处理。

## 2. 存储

一份 JSON 文件（`dataFile`），每次采样后整体原子重写。

| 记录 | 结构 | 保留期 |
| --- | --- | --- |
| 快照 `entries[]` | `{t, p, w, r, i, g?}`：只含公开署名的贡献者，`points`/周/月数组按相同顺序加稳定整数 id；`g` 是所有人合成的站点总量 | `keepDays`（默认 400 天），滚动删除；90 天前按 6 小时抽稀 |
| 本地视图状态 `leftmarks`、`logline` | `leftmarks` 是“时间轴记录点”（图表左界）的时间戳集合；`logline` 是增速纵轴线性/对数的分界值 | 直到重置 |

没有更深的归档或导出：超过 `keepDays` 的逐人记录会被删掉。个人曲线直接由这些快照里的逐人积分还原，没有单独的曲线表或接口；积分分布按贡献者逐个展示（匿名行显示“匿名”），不做分组合并。周/月最终成绩由 WFSim 官方结期归档承担。文件格式为 `v4`；旧 `v3` 文件因曾按人保存匿名贡献者而不读——`v3` 是本服务自己的早期格式（从作者的独立项目移植而来），不是上游 WFSim 发布过的格式。

## 3. 匿名贡献者

- 匿名行不生成 id、名字或个人记录，只保留裸数字：其 points 计入每条快照的站点总量 `g`，并计入当前的积分分布图（该行显示为“匿名”，不带任何后缀）。因此不存在可跨 UTC 日拼接的个人记录，日界只需丢弃当天的裸数字。
- 匿名行永远不署名、也不会有个人历史：在贡献榜上显示名字就是同意，不需要第二个开关。
- 匿名贡献者之后公开署名时，从那一刻起重新记录；服务不回填其匿名期的 points。

## 4. 撤回、上游失联与长期汇总

- 该行转为匿名、或常规采样发现它不再出现在具名列表里时，下一步采样就停止记录并清掉这个人的名字和所有快照里的逐人点（撤回）；已经汇总进全站统计的部分不回改。
- 上游失联时 `/api/meta` 给出 `stale: true`，恢复采样后按当前具名列表继续记录。
- 名单消失按撤回处理：feed 是完整榜单，具名列表里没有了就不再保留其个人历史；不再贡献但仍在榜上的人继续保留到 `keepDays` 过期。
- 重新公开署名从零开始，不补记匿名期间。
- 采样按小时；具名即可记录，没有第二个授权开关。
- `server/tests/` 的离线样例覆盖具名即记录、匿名只进合计、转匿名撤回、匿名不跨天、上游失联、恢复署名、关闭引擎轮询后不发外网请求、畸形 URL 处理（`published-name.test.mjs`、`stale.test.mjs`、`deploy.test.mjs`）。
- feed 停止刷新时，页面不能继续把旧授权当成当前状态。当最后一次成功抓取早于 `max(2 × sampleMs, 2 小时)` 时，`/api/meta` 会给出 `stale: true`；feed 恢复后自动继续记录。
- 没有单独的删除接口：公开服务没有任何写入口。

## 5. 对外提供

| 接口 | 返回 | 可见性 |
| --- | --- | --- |
| `GET /api/meta` | 计数、采样周期、`retentionDays`、`keepDays`、最近上游时间、`stale` | 公开 |
| `GET /api/bootstrap` | 近期快照、id→名字表、key/profile 认人表、左边线、对数线、当前公开署名的成员列表 | 公开 |
| `GET /api/history` `?days=` | 快照序列 | 公开 |
| `GET /api/contributors` | 公开 feed 的代理 | 公开 |
| `GET /api/leftmarks`、`/api/logline` | 展示状态 | 公开 |
| `GET /api/engine-events` | 版本标记 | 公开，仅作信息展示 |

官方部署地址是 `https://stats.wfsim.app/`：独立浏览器源的根路径挂载，与 `https://wfsim.app` 隔离（主站 host-only 登录 Cookie 不跨子域共享）。`basePath` 仍可用于带前缀的挂载，但官方服务使用空根路径。

所有 `/api/*` 的写操作一律返回 `405`；维护操作在 HTTP 服务停止后于本机通过 `server/tools/dc.js` 执行（lock 文件防止并发写入）。CORS 只回应 WFSim 的固定 origin（`https://wfsim.app`、`https://www.wfsim.app`、`https://stats.wfsim.app`），绝不为 `*`。

## 6. 运行评审 demo

```
cd server
DC_DEMO=1 DC_DATA=data/sample.json node server.js
```

`sample.json` 为合成数据（`server/tools/make-sample.mjs` 生成，固定种子，无真实账号，30 天 720 条小时快照）。demo 模式不抓上游、不写任何数据、也不创建 lock 文件。
