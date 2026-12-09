# WFSim 使用、引用与合作声明

*本页为英文版（[/reuse](https://wfsim.app/reuse)）的简体中文译本，**如有出入一律以英文版为准**。*

## 攻略、视频与直播

欢迎在你的原创攻略、视频或直播中引用 WFSim 的单条实测数据与基准成绩，或摘录实测报告片段以说明配装与对比结论。WFSim 授予全球范围、免版税的使用许可，包括带有平台广告分成或商业推广收入的内容；只要符合以下署名要求，无需事先联系即可直接发布。

请注明出处为 **WFSim** 并附带对应页面或配装分享链接；若引用社区贡献者的实测条目，请同时署名条目中记录的贡献者；展示伤害或效率分数时，请标明对应的基准或战斗条件以便读者复现。在视频或直播中，来源链接可放在简介或置顶说明中。

例如对比两套 Braton 配装时，请同时注明所用基准条件并标注 [WFSim 的 Braton 页面](https://wfsim.app/zh/weapons/Braton)；如希望观众自行验证，可附带配装分享链接。

## 第三方 App、机器人与插件集成

WFSim 欢迎围绕项目构建的独立工具——包括手机/桌面辅助 App、聊天机器人、游戏浮窗、配装链接启动器与社区算力客户端——前提是保持独立品牌标识，并向玩家清晰展示 WFSim 的数据来源。

- **鼓励直接做（无需事先申请）：**通过 `https://wfsim.app/zh/weapons/<id>` 或分享链接引导用户在浏览器中打开 WFSim 复现或模拟；在跳转按钮上清晰标注来源（如“在 WFSim 中打开”或“由 WFSim 提供模拟”）；在公开速率限制内，按需调用 [机器可读页面](https://wfsim.app/llms.txt)、公开榜单目录或 [MCP](https://mcp.wfsim.app/mcp) / [A2A](https://mcp.wfsim.app/a2a) 接口。
- **必须做到：**凡展示 WFSim 计算结果、榜单排名或实测数据处，均须保留显性的 **WFSim** 署名及可点击回链（`wfsim.app`）；引用 DPS/KPM 成绩时须保留对应的基准或战斗场景上下文；合理缓存已发布接口结果而非高频轮询；若修改 WFSim 引擎并作为网络服务提供给远程用户，须严格遵守 [AGPL-3.0-or-later](https://github.com/magenie33/wfsim/blob/main/LICENSE) 向远程用户提供对应修改源码（如需闭源商用集成，请联系获取商业授权）。
- **明确禁止（红线）：**禁止去署名“白牌”包装（隐藏 WFSim 来源或将 WFSim 计算结果冒充为自家算法产出）；禁止批量抓取或镜像全站榜单与实测库以建立替代数据库；禁止通过代理池或多账号绕过服务速率限制；禁止将 WFSim 名称或 Logo 用作自家产品标识、或暗示官方联名与背书（详见 [TRADEMARK.md](https://github.com/magenie33/wfsim/blob/main/TRADEMARK.md)）；禁止读取游戏内存、注入游戏进程，或集成任何违反 [Digital Extremes 内容政策](https://www.warframe.com/en/contentpolicy) 的功能。
## 搜索引擎与 AI 问答

搜索引擎、AI 助手与 AI 模型可抓取、索引、检索并学习 WFSim 的公开网页及其 Markdown 孪生文档。展示答案时请保留原始结果链接，方便读者核验配装与假设条件。[机器可读索引](https://wfsim.app/llms.txt) 汇总了无需启动模拟器即可读取的武器、战甲、同伴与机制页面。请跨查询缓存已发布文件并遵守速率限制；公开榜单目录之外的动态 `/api/` 接口仍按 [robots.txt](https://wfsim.app/robots.txt) 禁止抓取。

## 数据集、开源许可与商业授权

WFSim 对其享有权利的实测报告与基准数据集采用 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 许可。若需商业数据推送、定期同步榜单副本，或将校准数据集集成进商业产品且超出上述许可与法定例外范围，请 [联系 WFSim 洽谈授权](mailto:magenie33@moginlabs.com)。

模拟引擎按 [AGPL-3.0-or-later](https://github.com/magenie33/wfsim/blob/main/LICENSE) 开源（包含商业用途）。若将修改后的引擎作为网络服务运行，须按协议向远程交互用户提供对应源码；如需闭源集成的商业许可，请发邮件至同一联系地址。[商标政策](https://github.com/magenie33/wfsim/blob/main/TRADEMARK.md) 允许如实署名与说明兼容性，但将名称或 Logo 作为自家产品标识或宣称官方背书须事先获得许可。

## 品牌赞助与项目合作

WFSim 欢迎品牌赞助、分语区独占展示位、社区挑战活动、创作者联动、定制配装对比与深度技术集成。请 [发邮件联系 WFSim](mailto:magenie33@moginlabs.com)，说明目标语区、合作形式或研究主题，双方在启动前书面确认范围、费用与署名方式。

- **合作方可获得：**按语区独立配置、清晰标注且无竞品广告干扰的干净展示位，双方确认的合规宣传素材与专属兑换码，以及覆盖视口可见曝光、独立触达与互动转化的第一方实测复盘报告。
- **明确不可触碰的边界：**赞助商与合作方不得干预武器评分、榜单排名、模拟公式或任何评测结论；所有公开成绩对所有人适用同一套 [评测方法](https://wfsim.app/zh/method) 与公共算力队列规则。WFSim 拒绝任何弹窗广告、诱导下载、外挂/脚本/宏、现金交易（RMT）、账号交易，以及任何暗示获得 Digital Extremes 官方背书的素材。
相关报道与内容中须明确标明项目赞助方。凡涉及 Warframe 素材的使用，均受 [Digital Extremes 内容政策](https://www.warframe.com/en/contentpolicy) 约束。

## 本声明的适用范围

本授权仅涵盖 WFSim 拥有或有权转授的材料。游戏客观事实可独立报道；Warframe 美术与卡片文本归 Digital Extremes 所有，各类权属详见 [数据权属说明](https://github.com/magenie33/wfsim/blob/main/LICENSE-DATA.md)。既有开源/共享协议及适用法律下的合理使用、引用、研究与合规数据分析例外继续有效。
