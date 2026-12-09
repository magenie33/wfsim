# WFSim 使用、引用與合作聲明

*本頁為英文版（[/reuse](https://wfsim.app/reuse)）的繁體中文譯本，**如有出入一律以英文版為準**。*

## 攻略、影片與實況

歡迎在你的原創攻略、影片或實況中引用 WFSim 的單筆實測數據與基準成績，或摘錄實測報告片段來說明配裝與比較結論。WFSim 授予全球範圍、免版稅的使用許可，包含具備廣告分潤或商業業配收益的內容；只要符合以下署名規範，無需事先聯繫即可發布。

請標註出處為 **WFSim** 並附上對應頁面或配裝分享連結；若引用社群貢獻者的實測條目，請同時署名條目中記載的貢獻者；展示傷害或效率分數時，請標明對應的基準或戰鬥條件以便讀者重現。在影片或實況中，來源連結可置於資訊欄或置頂說明。

例如比較兩套 Braton 配裝時，請列出使用的基準條件並標註 [WFSim 的 Braton 頁面](https://wfsim.app/tc/weapons/Braton)；若希望觀眾親自驗證，可附上配裝分享連結。

## 第三方 App、機器人與外掛整合

WFSim 歡迎圍繞專案打造的獨立工具——包括手機／桌面輔助 App、聊天機器人、遊戲浮窗、配裝連結啟動器與社群算力用戶端——前提是維持獨立品牌識別，並向玩家清楚揭露 WFSim 的資料來源。

- **鼓勵直接採用（無需事先申請）：**透過 `https://wfsim.app/tc/weapons/<id>` 或分享連結引導使用者於瀏覽器開啟 WFSim 重現或模擬；在按鈕上清楚標示來源（例如「在 WFSim 中開啟」或「由 WFSim 提供模擬」）；在公開速率限制內，按需查詢 [機器可讀頁面](https://wfsim.app/llms.txt)、公開榜單目錄或 [MCP](https://mcp.wfsim.app/mcp) / [A2A](https://mcp.wfsim.app/a2a) 介面。
- **必須做到：**凡顯示 WFSim 計算結果、榜單排名或實測數據處，均須保留明顯的 **WFSim** 署名與可點擊回連（`wfsim.app`）；引用 DPS／KPM 成績時須附上對應基準或戰鬥條件；快取已發布回應而非高頻輪詢；若修改 WFSim 引擎並作為網路服務提供予遠端使用者，須遵守 [AGPL-3.0-or-later](https://github.com/magenie33/wfsim/blob/main/LICENSE) 提供對應修改原始碼（如需閉源商用整合，請聯繫洽談商業授權）。
- **明確禁止（紅線）：**禁止去除署名進行「白牌」包裝（隱藏 WFSim 來源或將 WFSim 計算結果冒充為自家演算法）；禁止大量抓取或鏡像全站榜單與實測庫建立替代資料庫；禁止透過代理池或多帳號繞過速率限制；禁止將 WFSim 名稱或 Logo 作為自家產品識別或暗示官方背書（詳見 [TRADEMARK.md](https://github.com/magenie33/wfsim/blob/main/TRADEMARK.md)）；禁止讀取遊戲記憶體、注入遊戲程序，或整合任何違反 [Digital Extremes 內容政策](https://www.warframe.com/en/contentpolicy) 之功能。
## 搜尋引擎與 AI 問答

搜尋引擎、AI 助理與 AI 模型可抓取、索引、檢索並學習 WFSim 的公開網頁與 Markdown 孿生檔案。提供回覆時請保留原始結果連結，方便讀者查核配裝與假設條件。[機器可讀索引](https://wfsim.app/llms.txt) 收錄無需啟動模擬器即可讀取的武器、戰甲、同伴與機制頁面。請跨查詢快取已發布檔案並遵守速率限制；公開榜單目錄以外的動態 `/api/` 端點依 [robots.txt](https://wfsim.app/robots.txt) 維持禁止抓取。

## 資料集、開源授權與商業授權

WFSim 對其享有權利之實測報告與基準資料集採用 [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) 授權。若需商業資料串流、定期同步榜單副本，或將校準資料集整合至商業產品且超出既有授權與法定例外，請 [聯繫 WFSim 洽談授權](mailto:magenie33@moginlabs.com)。

模擬引擎以 [AGPL-3.0-or-later](https://github.com/magenie33/wfsim/blob/main/LICENSE) 開源（包含商業用途）。若將修改版本作為網路服務運作，須依條款向遠端互動使用者提供對應原始碼；若需專有閉源整合授權，請寄信至同一地址。[商標政策](https://github.com/magenie33/wfsim/blob/main/TRADEMARK.md) 允許如實署名與說明相容性，但將名稱或 Logo 作為自身產品識別或宣稱官方背書須事先取得許可。

## 品牌贊助與專案合作

WFSim 歡迎品牌贊助、分語區獨占展示位、社群挑戰賽、創作者聯名、委託配裝對比與客製技術整合。請 [來信聯繫 WFSim](mailto:magenie33@moginlabs.com) 說明目標語區、合作形式或研究題目，雙方於啟動前以書面確認範圍、費用與署名方式。

- **合作方可獲得：**依語區獨立配置、明確標示且無競品廣告干擾的乾淨版位，雙方確認之合規素材與專屬兌換碼，以及涵蓋可視曝光、獨立觸及與互動轉換的第一方實測結案報告。
- **絕不妥協的邊界：**贊助商與合作方不得干涉武器評分、榜單排名、模擬公式或任何評測結論；所有公開成績對所有人適用相同的 [評測方法](https://wfsim.app/method) 與公共算力佇列規則。WFSim 不接受彈窗廣告、誘導下載、外掛／腳本／巨集、現金交易（RMT）、帳號交易，或任何暗示 Digital Extremes 官方背書之內容。
相關報導與宣傳中須明確揭露專案贊助方。Warframe 素材之使用均受 [Digital Extremes 內容政策](https://www.warframe.com/en/contentpolicy) 規範。

## 本授權涵蓋範圍

本許可僅涵蓋 WFSim 擁有或有權授權之材料。遊戲客觀事實可獨立報導；Warframe 美術與卡片文字歸 Digital Extremes 所有，各類權利歸屬詳見 [資料權利說明](https://github.com/magenie33/wfsim/blob/main/LICENSE-DATA.md)。既有授權條款與適用法律下之合理使用、引用、研究與合法資料分析例外持續有效。
