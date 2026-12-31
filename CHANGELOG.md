# Changelog

## [4.19.0](https://github.com/YSzEthan/serie-ys/compare/v4.18.0...v4.19.0) (2026-12-31)


### Features

* PR 列表的 head 縮寫保留多段編號 (#266) (#267) ([57b0315](https://github.com/YSzEthan/serie-ys/commit/57b031523a6a060c6b9f5746903cf7da11f87458))
* PR 列表依 CI 結果上色 (#277) (#278) ([612db79](https://github.com/YSzEthan/serie-ys/commit/612db7973986170f332c9375a2db081361b4a292))
* GitHub view 也能開啟 Shell (#279) (#280) ([5ed7780](https://github.com/YSzEthan/serie-ys/commit/5ed77808cad5b34a143a9a0f24aa5c9cc802e789))


### Bug Fixes

* hc pane 內改走 OSC 52 並偵測遠端 client (#270) (#271) ([4e4b046](https://github.com/YSzEthan/serie-ys/commit/4e4b04617d1aecbbe3c6a13dfa727ec131c9e0c6))


### Build System

* 同步 upstream v0.11.2 的依賴更新 (#272) (#274) ([f4fb333](https://github.com/YSzEthan/serie-ys/commit/f4fb333d275f8673a38eeba7ecd22afff6be9897))


### Tests

* 移植 upstream v0.11.2 圖形測試驗證 lane 引擎的 merge 走線 (#273) (#276) ([0d49dac](https://github.com/YSzEthan/serie-ys/commit/0d49dac8256c5f7c0ccdc6861e117b1d50513182))


### Chores

* 加入 CodeRabbit 設定讓進 dev 的 PR 自動 review (#268) (#269) ([24276fc](https://github.com/YSzEthan/serie-ys/commit/24276fc969ef741d0d09f735356ed6a742b6587c))

## [4.18.0](https://github.com/YSzEthan/serie-ys/compare/v4.17.0...v4.18.0) (2026-12-02)


### Features

* 窄螢幕（手機）支援：精簡 git graph 與 GitHub view 窄版 (#214) (#215) (#218) ([3cfd0e0](https://github.com/YSzEthan/serie-ys/commit/3cfd0e024cbd6922f64575c49eee1eae7cc10fcf))
* GitHub view 所有介面按 0 至底 (#219) (#220) ([350b8fb](https://github.com/YSzEthan/serie-ys/commit/350b8fb8b0e8c5386597b29dc40f87a92677aeb8))
* Detail 與 GitHub view 按 O 開啟 repo 首頁 (#221) ([293987e](https://github.com/YSzEthan/serie-ys/commit/293987e0fff5fa4b1639ab6de983332821f5c8bc))
* GitHub view 列表改為 #編號 狀態 標籤 @作者 標題，加 " 作者篩選 (#227) (#228) ([7866c66](https://github.com/YSzEthan/serie-ys/commit/7866c668c4b0ff60c70a5136043ea615bb9c3644))
* 狀態列選擇全部改為彈窗，統一 jkl／h／數字快選 (#229) (#230) ([185a7b9](https://github.com/YSzEthan/serie-ys/commit/185a7b95e19455d8c8a8a243d74a25710bfa9b79))
* 搜尋／過濾改為每次從空白開始、再按一次還原，調整輸入列 icon，修正 qq 離開 (#234) (#235) ([75c6eca](https://github.com/YSzEthan/serie-ys/commit/75c6ecacc35fce5640a680092c81c8e12da97411))
* GitHub 檢視 PR 列表編號後附 head branch (#244) (#245) ([005dc5f](https://github.com/YSzEthan/serie-ys/commit/005dc5ff892fdbeb37194db33e5af289ac4d632c))
* PR review 留言標示回覆數並隱藏回覆內容 (#246) (#247) ([464c203](https://github.com/YSzEthan/serie-ys/commit/464c20324ea778f43395c81359062f349838f41b))
* 支援滑鼠左鍵點擊與滾輪捲動 (#249) (#251) (#250) ([910a375](https://github.com/YSzEthan/serie-ys/commit/910a3758aa28752511985deff2e9abeaf95f10f2))
* PR preview 顯示 review 回應摘要 (#260) (#261) ([e40d61f](https://github.com/YSzEthan/serie-ys/commit/e40d61f5f23973abe86eec7ee884cd4e0a8120e8))


### Bug Fixes

* 狀態列顯示任何通知時，按任一鍵只消除訊息、不觸發其他動作 (#231) ([0a0e0e7](https://github.com/YSzEthan/serie-ys/commit/0a0e0e78640f9d2b10a1f0369522a3c71abd2d4b))
* 自我更新改看執行檔是否在 cargo 輸出目錄，debug 部署版也能 -U (#232) (#233) ([bbb285c](https://github.com/YSzEthan/serie-ys/commit/bbb285c0a7770a8cb201177aceb5b8a275ab5876))
* refresh 還原 inline user command 時帶入 view_area，terminal.clear 失敗也還原終端機 (#236) (#237) ([ed863d4](https://github.com/YSzEthan/serie-ys/commit/ed863d40bb74b3aa4da5ff35704f59fa60a943da))
* 彈窗的標題、群組標題與 footer 灰字改用 MUTED_FG，與其他灰字一致 (#238) (#239) ([c01b0ce](https://github.com/YSzEthan/serie-ys/commit/c01b0ce655ef8f815cf1a72854684cb2641672ad))
* 狀態列只顯示 git／GitHub 操作失敗，失敗訊息縮成 stderr 關鍵一行 (#240) (#241) ([7c53e17](https://github.com/YSzEthan/serie-ys/commit/7c53e17c5d110eb95fd4701df1d6a5fb14706429))
* 狀態列 Info／Success 通知 15 秒自動消失且不吞鍵 (#242) (#243) ([58b35c5](https://github.com/YSzEthan/serie-ys/commit/58b35c550b58eb9dd7930b027cc210e24e43f8be))
* 同步 upstream v0.11.0，修正同名 refs 選取與剪貼簿失敗，並以 jiff 取代 chrono (#252) (#253) ([1642049](https://github.com/YSzEthan/serie-ys/commit/16420498b9ffa49a70497fdc704d0480505c4378))


### Build System

* 同步 upstream v0.11.1 的依賴更新 (#262) (#263) ([2ca17ea](https://github.com/YSzEthan/serie-ys/commit/2ca17ea35a186f22ef78325b73c3e0b2a00641a3))


### Tests

* 補 upstream merge detour 場景的 graph snapshot 防回歸 (#256) (#257) ([16b2f04](https://github.com/YSzEthan/serie-ys/commit/16b2f04cb07f1f6ea28968a7adbe6ddb45be7dd2))
* 補 upstream #217 的平行 branch graph 場景，修 calc_edges 過期註解 (#258) (#259) ([d527a59](https://github.com/YSzEthan/serie-ys/commit/d527a59503cc97f6ef637440434da14d5569619d))


### CI

* 取消 Intel macOS (x86_64-apple-darwin) 版本的 build 與發佈 ([602c557](https://github.com/YSzEthan/serie-ys/commit/602c5570da345a75fad0569cb9cfd151d9b08332))
* beta 版號 N 改成每個基底版號從 1 重新計數 (#223) ([56252ae](https://github.com/YSzEthan/serie-ys/commit/56252ae3253d55dd4c85ab4a9802039168f427e7))


### Chores

* 版號 PR 改走 dev，移除 prepare_release 的 --pr 與 build_pr_map (#222) (#225) ([8fcc98c](https://github.com/YSzEthan/serie-ys/commit/8fcc98cb56cead6757f86081c3b921943559f9a3))
* release v4.17.0 (#254) ([f556757](https://github.com/YSzEthan/serie-ys/commit/f556757c2df5bf91b4903535b043fb856059e653))

## [4.17.0](https://github.com/YSzEthan/serie-ys/compare/v4.16.0...v4.17.0) (2026-11-22)


### Features

* 窄螢幕（手機）支援：精簡 git graph 與 GitHub view 窄版 (#214) (#215) (#218) ([3cfd0e0](https://github.com/YSzEthan/serie-ys/commit/3cfd0e024cbd6922f64575c49eee1eae7cc10fcf))
* GitHub view 所有介面按 0 至底 (#219) (#220) ([350b8fb](https://github.com/YSzEthan/serie-ys/commit/350b8fb8b0e8c5386597b29dc40f87a92677aeb8))
* Detail 與 GitHub view 按 O 開啟 repo 首頁 (#221) ([293987e](https://github.com/YSzEthan/serie-ys/commit/293987e0fff5fa4b1639ab6de983332821f5c8bc))
* GitHub view 列表改為 #編號 狀態 標籤 @作者 標題，加 " 作者篩選 (#227) (#228) ([7866c66](https://github.com/YSzEthan/serie-ys/commit/7866c668c4b0ff60c70a5136043ea615bb9c3644))
* 狀態列選擇全部改為彈窗，統一 jkl／h／數字快選 (#229) (#230) ([185a7b9](https://github.com/YSzEthan/serie-ys/commit/185a7b95e19455d8c8a8a243d74a25710bfa9b79))
* 搜尋／過濾改為每次從空白開始、再按一次還原，調整輸入列 icon，修正 qq 離開 (#234) (#235) ([75c6eca](https://github.com/YSzEthan/serie-ys/commit/75c6ecacc35fce5640a680092c81c8e12da97411))
* GitHub 檢視 PR 列表編號後附 head branch (#244) (#245) ([005dc5f](https://github.com/YSzEthan/serie-ys/commit/005dc5ff892fdbeb37194db33e5af289ac4d632c))
* PR review 留言標示回覆數並隱藏回覆內容 (#246) (#247) ([464c203](https://github.com/YSzEthan/serie-ys/commit/464c20324ea778f43395c81359062f349838f41b))
* 支援滑鼠左鍵點擊與滾輪捲動 (#249) (#251) (#250) ([910a375](https://github.com/YSzEthan/serie-ys/commit/910a3758aa28752511985deff2e9abeaf95f10f2))


### Bug Fixes

* 狀態列顯示任何通知時，按任一鍵只消除訊息、不觸發其他動作 (#231) ([0a0e0e7](https://github.com/YSzEthan/serie-ys/commit/0a0e0e78640f9d2b10a1f0369522a3c71abd2d4b))
* 自我更新改看執行檔是否在 cargo 輸出目錄，debug 部署版也能 -U (#232) (#233) ([bbb285c](https://github.com/YSzEthan/serie-ys/commit/bbb285c0a7770a8cb201177aceb5b8a275ab5876))
* refresh 還原 inline user command 時帶入 view_area，terminal.clear 失敗也還原終端機 (#236) (#237) ([ed863d4](https://github.com/YSzEthan/serie-ys/commit/ed863d40bb74b3aa4da5ff35704f59fa60a943da))
* 彈窗的標題、群組標題與 footer 灰字改用 MUTED_FG，與其他灰字一致 (#238) (#239) ([c01b0ce](https://github.com/YSzEthan/serie-ys/commit/c01b0ce655ef8f815cf1a72854684cb2641672ad))
* 狀態列只顯示 git／GitHub 操作失敗，失敗訊息縮成 stderr 關鍵一行 (#240) (#241) ([7c53e17](https://github.com/YSzEthan/serie-ys/commit/7c53e17c5d110eb95fd4701df1d6a5fb14706429))
* 狀態列 Info／Success 通知 15 秒自動消失且不吞鍵 (#242) (#243) ([58b35c5](https://github.com/YSzEthan/serie-ys/commit/58b35c550b58eb9dd7930b027cc210e24e43f8be))
* 同步 upstream v0.11.0，修正同名 refs 選取與剪貼簿失敗，並以 jiff 取代 chrono (#252) (#253) ([1642049](https://github.com/YSzEthan/serie-ys/commit/16420498b9ffa49a70497fdc704d0480505c4378))


### CI

* 取消 Intel macOS (x86_64-apple-darwin) 版本的 build 與發佈 ([602c557](https://github.com/YSzEthan/serie-ys/commit/602c5570da345a75fad0569cb9cfd151d9b08332))
* beta 版號 N 改成每個基底版號從 1 重新計數 (#223) ([56252ae](https://github.com/YSzEthan/serie-ys/commit/56252ae3253d55dd4c85ab4a9802039168f427e7))


### Chores

* 版號 PR 改走 dev，移除 prepare_release 的 --pr 與 build_pr_map (#222) (#225) ([8fcc98c](https://github.com/YSzEthan/serie-ys/commit/8fcc98cb56cead6757f86081c3b921943559f9a3))

## [4.16.0](https://github.com/YSzEthan/serie-ys/compare/v4.15.0...v4.16.0) (2026-11-01)


### Features

* dev merge 後自動發 beta pre-release，新增 --beta 選項決定是否接受測試版 (#187) (#188) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 分頁支援 Shift+Tab 反向切換 (#191) (#192) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 新增 CI 監測 tab，只輪詢進行中的 PR (#193) (#194) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 的 Δ 依已用比例分綠／黃／紅上色，門檻收進 -h 精靈群組 (#196) (#197) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* git view 新增 P 鍵 push 目前 branch (#206) (#207) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* git view 新增 O 鍵用瀏覽器開 repo 首頁 (#208) (#209) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 支援數字鍵 1~4 直接切換分頁 (#211) (#213) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 分頁標籤顯示數字鍵提示 [1]~[4] (#211) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))


### Bug Fixes

* merge PR 表單在勾選項上方加「合併後一併刪除：」說明 (#189) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* 虛擬游標改為插入輸入字串，不再蓋掉游標所在字元 (#198) (#200) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))
* GitHub view 按 p merge 時即時查本機 branch，不再用載入時的快照 (#202) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))


### Refactors

* -h 精靈主選單依功能分類成巢狀子選單 (#204) (#205) ([#210](https://github.com/YSzEthan/serie-ys/pull/210))


### CI

* PR merge 進 dev 時依 Closes 等關鍵字自動關閉 issue ([#210](https://github.com/YSzEthan/serie-ys/pull/210))


### Chores

* dev 補上 v4.15.0 版號與 CHANGELOG ([#203](https://github.com/YSzEthan/serie-ys/pull/203))

## [4.15.0](https://github.com/YSzEthan/serie-ys/compare/v4.14.0...v4.15.0) (2026-10-27)


### Features

* dev merge 後自動發 beta pre-release，新增 --beta 選項決定是否接受測試版 (#187) (#188) ([e5f4899](https://github.com/YSzEthan/serie-ys/commit/e5f4899c2accea1cfe0e4124fb0213cf6f57cb38))
* GitHub view 分頁支援 Shift+Tab 反向切換 (#191) (#192) ([dab2f0e](https://github.com/YSzEthan/serie-ys/commit/dab2f0e7890473557d6bb0dfe59985af6bcd9709))
* GitHub view 新增 CI 監測 tab，只輪詢進行中的 PR (#193) (#194) ([134feb7](https://github.com/YSzEthan/serie-ys/commit/134feb7e01f3873fea4ee4eb21b1a8f7ab3f9b9d))


### Bug Fixes

* merge PR 表單在勾選項上方加「合併後一併刪除：」說明 (#189) ([afc0650](https://github.com/YSzEthan/serie-ys/commit/afc0650e11b36c437a046b5f9b00486ae0e79fcd))


### CI

* 升級 GitHub Actions 以消除 Node.js 20 deprecation 警告 (#185) (#186) ([ba22e84](https://github.com/YSzEthan/serie-ys/commit/ba22e84632f361bd3f5e0f03180d5dd0b56a5e31))

## [4.14.0](https://github.com/YSzEthan/serie-ys/compare/v4.13.0...v4.14.0) (2026-10-27)


### Features

* GitHub view merge PR 改為表單彈窗加確認彈窗 (#183) (#184) ([#184](https://github.com/YSzEthan/serie-ys/pull/184))

## [4.13.0](https://github.com/YSzEthan/serie-ys/compare/v4.12.1...v4.13.0) (2026-10-22)


### Features

* GitHub view 變更行數加上與目標數的差值 Δ，目標數可在精靈設定 (#181) (#182) ([#182](https://github.com/YSzEthan/serie-ys/pull/182))

## [4.12.1](https://github.com/YSzEthan/serie-ys/compare/v4.12.0...v4.12.1) (2026-10-22)


### Bug Fixes

* 刪除 remote branch 與追蹤 ref 改用 push :ref／branch -Dr 並放行 origin ref hook (#178) (#179) ([2f99797](https://github.com/YSzEthan/serie-ys/commit/2f9979753e3fbbf7b15caf15f821bfb789c1bba2))


### CI

* 發版改為併進最後一個功能 PR (#176) (#177) ([e77d443](https://github.com/YSzEthan/serie-ys/commit/e77d4437969f4aa0a245b235e102e7daab74cc34))

## [4.12.0](https://github.com/YSzEthan/serie-ys/compare/v4.11.0...v4.12.0) (2026-10-22)


### Features

* refs 介面刪除 remote branch 可分別勾選本機分支、GitHub 分支、本機追蹤分支 (#172) (#173) ([e7a437a](https://github.com/YSzEthan/serie-ys/commit/e7a437a1040047885b46830a36a7156c6d537079))


### CI

* 版號改手動維護，打 tag 才 build 並發版 (#170) (#171) ([c01f8e9](https://github.com/YSzEthan/serie-ys/commit/c01f8e933043c547d01c6362afd57aac1e0d44a3))

## [4.11.0](https://github.com/YSzEthan/serie-ys/compare/v4.10.0...v4.11.0) (2026-10-21)


### Features

* gh 介面 merge PR 多問是否刪除本機追蹤分支 (#168) (#169) ([82ca756](https://github.com/YSzEthan/serie-ys/commit/82ca7567ada5086becfb30a22ed900d340539db3))

## [4.10.0](https://github.com/YSzEthan/serie-ys/compare/v4.9.2...v4.10.0) (2026-10-20)


### Features

* 按鍵衝突改依畫面判斷，並新增 p = git pull --ff-only (#165) (#166) (#167) ([2de90d5](https://github.com/YSzEthan/serie-ys/commit/2de90d56efafb23ead83fc627a57f319656a0e54))

## [4.9.2](https://github.com/YSzEthan/serie-ys/compare/v4.9.1...v4.9.2) (2026-10-19)


### Bug Fixes

* 修正 gh 介面 PR 預覽 inline code 右側殘留灰格 (#163) (#164) ([6eccb05](https://github.com/YSzEthan/serie-ys/commit/6eccb05b0f428bf57b8679232ec08e09fd0defa1))

## [4.9.1](https://github.com/YSzEthan/serie-ys/compare/v4.9.0...v4.9.1) (2026-10-19)


### Bug Fixes

* 修正 gh 介面切換分頁後殘留 Branches 卡片與 graph 殘影 (#161) (#162) ([d064753](https://github.com/YSzEthan/serie-ys/commit/d06475307410ded65abda819af7e6b311e54b65f))

## [4.9.0](https://github.com/YSzEthan/serie-ys/compare/v4.8.0...v4.9.0) (2026-10-18)


### Features

* 升級 Ratatui 0.30.2 與依賴、移植 commit marking、Branches 分頁改用 GitHub 資料來源 (#155) (#156) (#157) (#158) (#159) (#160) ([d901607](https://github.com/YSzEthan/serie-ys/commit/d9016076ee663400e22c825cf04f501f862cdeed))

## [4.8.0](https://github.com/YSzEthan/serie-ys/compare/v4.7.1...v4.8.0) (2026-10-17)


### Features

* gh 介面新增 Branches 分頁，並把 PR 的 CI 與 Commit 區塊移到 Body 之前 (#152, #153) (#154) ([aa615d6](https://github.com/YSzEthan/serie-ys/commit/aa615d6df71b441a6a0283f09074b16737da57e5))

## [4.7.1](https://github.com/YSzEthan/serie-ys/compare/v4.7.0...v4.7.1) (2026-10-04)


### Bug Fixes

* herdr 內複製改走 OSC 52、開 URL 遇遠端 client 改顯示 (#149) (#150) (#151) ([220bb31](https://github.com/YSzEthan/serie-ys/commit/220bb31351e6a693efb90abf81a3d92c2cec6d9b))


### Tests

* 移植 upstream v0.9.2 圖形測試，驗證欄位重用不會造成邊重疊 (#147) (#148) ([9f5decf](https://github.com/YSzEthan/serie-ys/commit/9f5decf85e7582c78a5f21bea59f8eea829d9310))

## [4.7.0](https://github.com/YSzEthan/serie-ys/compare/v4.6.1...v4.7.0) (2026-10-02)


### Features

* 所有提示走 rust-i18n，支援 English／繁體中文並可在 -h 精靈切換 (#144, #145) (#146) ([406d32f](https://github.com/YSzEthan/serie-ys/commit/406d32f6453dc5c859a2e3a3d172523786bfbaff))

## [4.6.1](https://github.com/YSzEthan/serie-ys/compare/v4.6.0...v4.6.1) (2026-09-30)


### Bug Fixes

* 按 g 進 GitHub 視圖時一律重新抓取快取資料 (#142) (#143) ([e4b3d70](https://github.com/YSzEthan/serie-ys/commit/e4b3d704554c844e57204c525ea77b022b5df747))

## [4.6.0](https://github.com/YSzEthan/serie-ys/compare/v4.5.1...v4.6.0) (2026-09-29)


### Features

* PR 預覽顯示 CI check 明細，刷新時補償捲動位移 (#138, #140) (#141) ([90ec19d](https://github.com/YSzEthan/serie-ys/commit/90ec19db2ade99a9e68fbaaa731ff87a4e859d9a))

## [4.5.1](https://github.com/YSzEthan/serie-ys/compare/v4.5.0...v4.5.1) (2026-09-29)


### Performance

* GitHub 視圖 timeline 請求加 debounce (#137) (#139) ([11129c3](https://github.com/YSzEthan/serie-ys/commit/11129c3a47e2d921e93dad29abd7063a937d2b6a))

## [4.5.0](https://github.com/YSzEthan/serie-ys/compare/v4.4.0...v4.5.0) (2026-09-28)


### Features

* 百萬 commit 大 repo 效能優化 (#115) (#136) ([2390603](https://github.com/YSzEthan/serie-ys/commit/239060387c879ffb2579f835431bc3eae9720f05))

## [4.4.0](https://github.com/YSzEthan/serie-ys/compare/v4.3.0...v4.4.0) (2026-09-26)


### Features

* GitHub 模式 merge PR 後可一併刪除本地分支 (#126) (#127) ([6440200](https://github.com/YSzEthan/serie-ys/commit/64402002766960b4fb89ced14c4f4d70c6433ccc))

## [4.3.0](https://github.com/YSzEthan/serie-ys/compare/v4.2.0...v4.3.0) (2026-09-25)


### Features

* GitHub label 色塊顯示、commit list 捲動邊距與多項清理 (#109, #110, #111, #112) (#113) ([b246447](https://github.com/YSzEthan/serie-ys/commit/b24644770e864b63a9b298c9cf5dcbd0e1fa41a5))

## [4.2.0](https://github.com/YSzEthan/serie-ys/compare/v4.1.0...v4.2.0) (2026-09-24)


### Features

* PR preview base ← head 列顯示變更行數，內容區段分隔線打滿寬度 (#106) (#108) ([3da21ac](https://github.com/YSzEthan/serie-ys/commit/3da21ac6ab9b3f195db3d0de499355639a01aaed))

## [4.1.0](https://github.com/YSzEthan/serie-ys/compare/v4.0.0...v4.1.0) (2026-09-17)


### Features

* 搜尋選項瀏覽模式可切換並沿用、新增限定比對欄位 target (#103)(#104) (#105) ([f8ee0f7](https://github.com/YSzEthan/serie-ys/commit/f8ee0f76c7af8d96aae61992f0d7524cd3ff9dc0))

## [4.0.0](https://github.com/YSzEthan/serie-ys/compare/v3.6.1...v4.0.0) (2026-09-15)


### ⚠ BREAKING CHANGES

* auto-fetch 預設行為改變，不再固定執行 prune。若原本 仰賴 auto-fetch 自動清除已刪除的遠端分支追蹤，請設定 fetch.prune=true 或加上 --fetch-prune=on 才能維持舊行為。

### Features

* 精靈新增 --fetch-prune，auto-fetch 預設不再固定 prune (#101) (#102) ([e8b95c2](https://github.com/YSzEthan/serie-ys/commit/e8b95c2c42e3f40ad0f99567c482e6fb39628efe))

## [3.6.1](https://github.com/YSzEthan/serie-ys/compare/v3.6.0...v3.6.1) (2026-09-03)


### Bug Fixes

* refresh 保留搜尋／篩選狀態，作者名稱經 .mailmap 解析 (#99) (#100) ([00a1f56](https://github.com/YSzEthan/serie-ys/commit/00a1f569455544be39bd94c93f905e6e46c44b04))

## [3.6.0](https://github.com/YSzEthan/serie-ys/compare/v3.5.0...v3.6.0) (2026-09-01)


### Features

* 執行檔替換自動重啟、auto-fetch 觸發彈窗、PR review 留言預覽、shift+M 分支點選擇、merge PR 分支修正 (#90)(#92)(#93)(#94)(#97) (#98) ([118537d](https://github.com/YSzEthan/serie-ys/commit/118537df0a80c38f7626b320e8edb01c0de259f8))

## [3.5.0](https://github.com/YSzEthan/serie-ys/compare/v3.4.0...v3.5.0) (2026-08-25)


### Features

* auto-fetch 自動偵測與倒數、M 跳 child commit、內嵌命令列修正 (#81)(#83)(#84)(#87)(#88) (#82) ([e37c51d](https://github.com/YSzEthan/serie-ys/commit/e37c51dafdb8bdc76a9881b64417f819c2ecce1d))

## [3.4.0](https://github.com/YSzEthan/serie-ys/compare/v3.3.1...v3.4.0) (2026-08-21)


### Features

* 新增內嵌命令列，支援 Working changes 列與使用者 shell alias (#79) (#80) ([047dd7c](https://github.com/YSzEthan/serie-ys/commit/047dd7cc1a7c6a47c2c41eee22328bc817f0642c))

## [3.3.1](https://github.com/YSzEthan/serie-ys/compare/v3.3.0...v3.3.1) (2026-08-16)


### Bug Fixes

* 自動更新加上下載中提示，並避免凍結使用者輸入 (#77) (#78) ([c2c42c5](https://github.com/YSzEthan/serie-ys/commit/c2c42c5385f985deeae0289ce96c9e98ae9bf885))

## [3.3.0](https://github.com/YSzEthan/serie-ys/compare/v3.2.0...v3.3.0) (2026-08-16)


### Features

* Release Notes 內文限制閱讀寬度並水平置中 (#75) (#76) ([f82ab98](https://github.com/YSzEthan/serie-ys/commit/f82ab98dc0d692a7ce7667e854490bab765126e3))

## [3.2.0](https://github.com/YSzEthan/serie-ys/compare/v3.1.0...v3.2.0) (2026-08-16)


### Features

* 更新後首次啟動自動顯示 Release Notes (#73) (#74) ([fa3e8f0](https://github.com/YSzEthan/serie-ys/commit/fa3e8f0375a7eacd63ed299ce7876321b5a9327d))

## [3.1.0](https://github.com/YSzEthan/serie-ys/compare/v3.0.0...v3.1.0) (2026-08-15)


### Features

* gh detail commit 集中成一區，簡化分隔線邏輯 (#71) (#72) ([c1db811](https://github.com/YSzEthan/serie-ys/commit/c1db811717be6bcbe35d7a80a94dd6cebb32d43a))

## [3.0.0](https://github.com/YSzEthan/serie-ys/compare/v2.7.3...v3.0.0) (2026-08-13)


### ⚠ BREAKING CHANGES

* [keybind] 底下的 action 一旦被使用者設定快捷鍵，會完全 取代它的預設鍵位，不再是疊加。例如 navigate_down = ["ctrl-n"] 之後，預設 的 j/down 不再對 navigate_down 生效；把快捷鍵設成 [] 則是這個規則的特例， 用來明確停用一個 action（過去文件宣稱但沒有實作）。

### Features

* wizard 架構重構 + 顏色／keybind 編輯器 (#61)(#66)(#69)(#70) (#68) ([badd122](https://github.com/YSzEthan/serie-ys/commit/badd12286c2fa4cba4bb6568775554a5885d6980))

## [2.7.3](https://github.com/YSzEthan/serie-ys/compare/v2.7.2...v2.7.3) (2026-08-12)


### Refactors

* TOML 架構重整，補漏鍵、合併 [ui.*] 單鍵區塊、[graph.color] 歸位到 [color.graph] (#60) (#64) ([6383bad](https://github.com/YSzEthan/serie-ys/commit/6383badf51deb73f2d2c8d0adb1890b3e8426ec1))


### CI

* 版號規範補齊 11 種 type，格式檢查前移到 lefthook 與 PR 標題 (#65) ([7995aa9](https://github.com/YSzEthan/serie-ys/commit/7995aa9941ba2af82ada696441cfec5d8363fd5a))

## [2.7.2](https://github.com/YSzEthan/serie-ys/compare/v2.7.1...v2.7.2) (2026-08-11)


### Bug Fixes

* 以 exe_is_stale() 收斂更新狀態判斷，解決多實例重複下載 (#59) (#63) ([cc2c43e](https://github.com/YSzEthan/serie-ys/commit/cc2c43e84a528b1d94212e934b9473b14ce0fcc9))

## [2.7.1](https://github.com/YSzEthan/serie-ys/compare/v2.7.0...v2.7.1) (2026-08-11)


### Bug Fixes

* gh CLI 呼叫加 timeout，並優化 GitHub 資料載入效率 (#57) (#58) ([ec7d8d7](https://github.com/YSzEthan/serie-ys/commit/ec7d8d7e4ecfbd9ba9fca9715fa68f38e9cd1254))

## [2.7.0](https://github.com/YSzEthan/serie-ys/compare/v2.6.0...v2.7.0) (2026-08-11)


### Features

* 自動更新新增三態模式、可調間隔、自動重啟，設定檔跟著執行檔走 (#55) (#56) ([68da156](https://github.com/YSzEthan/serie-ys/commit/68da15602e40ad314b237c7657c7cbea874ced5c))

## [2.6.0](https://github.com/YSzEthan/serie-ys/compare/v2.5.1...v2.6.0) (2026-08-10)


### Features

* -V 列出所有選項、自我更新加入 y/n 確認 (#53) (#54) ([169909b](https://github.com/YSzEthan/serie-ys/commit/169909b067bd4bfccac8d928de7e1cc7201191b9))


### Refactors

* truncate_line 兩條路徑併回一條，刪掉 str_width (#52) ([0b847d4](https://github.com/YSzEthan/serie-ys/commit/0b847d4a1cb226c465e76768c0e45f2b33ca7397))

## [2.5.1](https://github.com/YSzEthan/serie-ys/compare/v2.5.0...v2.5.1) (2026-08-10)


### Bug Fixes

* GitHub view 提示列格式、Vercel HTML 留言、SSH/mosh 開連結三處修正 (#51) ([7f2433b](https://github.com/YSzEthan/serie-ys/commit/7f2433be5b02360eba99c778ee6bebd200eae2f6))

## [2.5.0](https://github.com/YSzEthan/serie-ys/compare/v2.4.1...v2.5.0) (2026-08-10)


### Features

* 新增自我更新功能，偵測 GitHub Release 新版並就地替換執行檔 (#50) ([fd4ad7a](https://github.com/YSzEthan/serie-ys/commit/fd4ad7ad1f4554b6cd42403648c37a5206622da5))

## [2.4.1](https://github.com/YSzEthan/serie-ys/compare/v2.4.0...v2.4.1) (2026-08-09)


### Bug Fixes

* diff pane 在每個 hunk 之間加分隔線 (#49) ([d6bae93](https://github.com/YSzEthan/serie-ys/commit/d6bae93790c6769dc4e67dc304f9c6f623e33947))

## [2.4.0](https://github.com/YSzEthan/serie-ys/compare/v2.3.1...v2.4.0) (2026-08-09)


### Features

* detail view diff pane 重做，自訂行號／header／行內差異／hunk 導航 (#47) (#48) ([4143143](https://github.com/YSzEthan/serie-ys/commit/41431432074a8de88af7835aaa47a826f9f2b41b))

## [2.3.1](https://github.com/YSzEthan/serie-ys/compare/v2.3.0...v2.3.1) (2026-08-08)


### Bug Fixes

* issue detail 的 timeline 查詢不再帶 PR 專屬片段 (#46) ([92043f2](https://github.com/YSzEthan/serie-ys/commit/92043f2715660ca7795ef1cefd64403b838512a0))

## [2.3.0](https://github.com/YSzEthan/serie-ys/compare/v2.2.1...v2.3.0) (2026-08-08)


### Features

* detail view 單檔 diff 預覽，狀態列提示改由 keybind 動態產生 (#43, #44) (#45) ([6222485](https://github.com/YSzEthan/serie-ys/commit/6222485472cce3f63f8b6e492590afe143b75c2b))

## [2.2.1](https://github.com/YSzEthan/serie-ys/compare/v2.2.0...v2.2.1) (2026-08-07)


### Bug Fixes

* GitHub Release 補上 CHANGELOG 區塊當說明文字 ([#42](https://github.com/YSzEthan/serie-ys/pull/42))

## [2.2.0](https://github.com/YSzEthan/serie-ys/compare/v2.1.0...v2.2.0) (2026-08-07)


### Features

* GitHub 視圖按 r 一併刷新 commit CI 狀態 (#39) ([#40](https://github.com/YSzEthan/serie-ys/pull/40))

## [2.1.0](https://github.com/YSzEthan/serie-ys/compare/v2.0.0...v2.1.0) (2026-08-07)


### Features

* merge 進 main 後自動算版號、寫 CHANGELOG、掛 tag 並發版 ([#37](https://github.com/YSzEthan/serie-ys/pull/37))


### Bug Fixes

* release CI 的 Cargo.lock 同步改直接改欄位，不呼叫 cargo metadata ([#38](https://github.com/YSzEthan/serie-ys/pull/38))

## [2.0.0](https://github.com/YSzEthan/serie-ys/compare/v1.9.0...v2.0.0) (2026-08-07)


### ⚠ BREAKING CHANGES

* 無對外相容性影響（CLI flag／設定檔 schema 都沒變）， 標記為 major 純粹是這次 GitHub 狀態管理架構重寫的版本里程碑判斷。

### Features

* --help/-V 說明文字改正體中文 ([b756d3c](https://github.com/YSzEthan/serie-ys/commit/b756d3c789ab5fbb6d0e08be17e569b0ab116dd5))
* -h 在 TTY 下改成互動選單，新增 -p 目錄瀏覽器 ([09351ef](https://github.com/YSzEthan/serie-ys/commit/09351efd839abe2536dac816531d4151180e48c9))
* double 改成只在不損失資訊時才合併同一欄的線 ([81d3590](https://github.com/YSzEthan/serie-ys/commit/81d359099387c4acf8a56a6eba9e4330089e4c5d))
* graph 寬度拆成 double-l／double-f，double-f 不再吃掉連線 ([3fb92e8](https://github.com/YSzEthan/serie-ys/commit/3fb92e89d78dcc781b5f46f5eedce4b732416225))
* single 寬度改用 box-drawing 接點字元，線不再互相吃掉 ([b8ea82b](https://github.com/YSzEthan/serie-ys/commit/b8ea82b27ed9834ee600034381421ac79eccbd6e)), closes [#29](https://github.com/YSzEthan/serie-ys/issues/29)
* 修掉 GitHub filter 切換的兩份 bug，順手解決 [#27](https://github.com/YSzEthan/serie-ys/issues/27) ([39aaca9](https://github.com/YSzEthan/serie-ys/commit/39aaca97f3cc2a38eb361eb098035206a6f0c292))
* 接上 GraphStyle，-s 旗標真正生效（graph 欄／marker 欄／inline detail 邊框） ([8b0f669](https://github.com/YSzEthan/serie-ys/commit/8b0f6691c84c261cd15d0231930e9ed4a680248e))
* 新增緊湊模式（-c/--compact），commit 文字貼齊該列 graph 實際延伸的位置 ([7f8bf59](https://github.com/YSzEthan/serie-ys/commit/7f8bf5988843f032867173ac52d0a9e7e7a56dcc))


### Bug Fixes

* --help 的 graph_width 敘述停在圖片時代，[PATH] 預設值印兩次 ([ffd341a](https://github.com/YSzEthan/serie-ys/commit/ffd341ad887e85f07b4f2261f138ebfcd7636735))
* exclude 排掉 /docs 讓打包出來的 crate 測試編不過 ([0afb292](https://github.com/YSzEthan/serie-ys/commit/0afb292cea491421c24e7906d0f2dfd8a773db5c))
* filter/search 輸入框打不出 g 與 ?，被 app 層攔去開 GitHub 與說明頁 ([a0aa105](https://github.com/YSzEthan/serie-ys/commit/a0aa105ac2a25e9d1b4df602231eda2f66703e53))
* keybind 解析用 byte 長度判斷單一字元，非 ASCII 鍵全被拒絕 ([1ed251e](https://github.com/YSzEthan/serie-ys/commit/1ed251e9810b6d8d384110b5b6d74434a70cc2bd))
* MSRV clippy 卡 uninlined_format_args，CI 重複跑兩次 ([b5124d1](https://github.com/YSzEthan/serie-ys/commit/b5124d1a06c7059d12b2e8cdd5afd14def3c9a04))
* spacer row 不再幫 ╰／╯ 多畫一條線，全 repo 註解改正體中文 ([60bc38b](https://github.com/YSzEthan/serie-ys/commit/60bc38b8e76263031df96cf2fa10736d7ed3bb39))
* ui.list.columns 預設順序在文件與 schema 都寫錯，補上釘住文件範例的測試 ([9eba061](https://github.com/YSzEthan/serie-ys/commit/9eba06190a27de3c4cec687da7c0f1845bdb1b2b))
* 窄終端不再拒絕啟動，改為降級或截斷（[#21](https://github.com/YSzEthan/serie-ys/issues/21)） ([daa49a8](https://github.com/YSzEthan/serie-ys/commit/daa49a8279f51e1edc82692f562bb02a396b560f))


### Refactors

* /simplify 收尾 —— 修正折疊不變式錯誤註解，補長度斷言，消掉一次 tuple round-trip ([9957957](https://github.com/YSzEthan/serie-ys/commit/99579572ed4f506711308b3444394a03a03da0b3))
* /simplify 收尾 —— 清掉 [#19](https://github.com/YSzEthan/serie-ys/issues/19) 三個 commit 留下的死欄位與重複結構 ([a7c2717](https://github.com/YSzEthan/serie-ys/commit/a7c2717447f02415de48bccab77fbbf61277a4fb))
* GlyphSet 欄位型別從 char 改成 &'static str ([8c9facc](https://github.com/YSzEthan/serie-ys/commit/8c9facce80122cdb4d17882cbb3833702869d2dc))
* PreviewCache 收成自帶失效判斷的獨立型別 ([0ceb888](https://github.com/YSzEthan/serie-ys/commit/0ceb88880b9a773250105f8b838d2f858e24faec)), closes [#24](https://github.com/YSzEthan/serie-ys/issues/24)
* TextCell 改存語義 Glyph，引入 GlyphSet ([c8179f0](https://github.com/YSzEthan/serie-ys/commit/c8179f0ddb458d3c25eecce50f2c4685bb3165f3)), closes [#19](https://github.com/YSzEthan/serie-ys/issues/19)
* 刪除 GraphColorSet 的死顏色欄位與 alpha 支援 ([95bbcf3](https://github.com/YSzEthan/serie-ys/commit/95bbcf37e4a626de8e89a889eb3ff5fd2e705108))
* 刪除 PNG 圖片渲染實作，只保留文字繪圖路徑 ([c8abdf3](https://github.com/YSzEthan/serie-ys/commit/c8abdf3145abd1653903ae307d41835e604b9468)), closes [#18](https://github.com/YSzEthan/serie-ys/issues/18)
* 合併 GraphStyle 兩份定義，加 Ascii 與 ANGULAR/ASCII 兩張 GlyphSet ([62d7018](https://github.com/YSzEthan/serie-ys/commit/62d701804ff25f30fce29ddfbd5a9c8a4a456d21))
* 從 App 抽出 StatusLineState，狀態機獨立成 src/app/status_line.rs ([f340a9d](https://github.com/YSzEthan/serie-ys/commit/f340a9d22ea17fab31cbc8441aee80f8cb0edb06)), closes [#26](https://github.com/YSzEthan/serie-ys/issues/26)
* 把「一個 graph 欄佔幾格」收斂成單一真相 ([dcd9413](https://github.com/YSzEthan/serie-ys/commit/dcd94133f79187b4c24591b36a7ec3106f2722a7))
* 拆分 view/github.rs（純搬家） ([2542694](https://github.com/YSzEthan/serie-ys/commit/25426947e644f86db59f60db18737090db4f81a3)), closes [#23](https://github.com/YSzEthan/serie-ys/issues/23)
* 拆分 widget/commit_list.rs（純搬家） ([3e5ea1f](https://github.com/YSzEthan/serie-ys/commit/3e5ea1f97075b4289efa2a0cd2d505d1b1ec5832)), closes [#25](https://github.com/YSzEthan/serie-ys/issues/25)
* 拆掉 GraphImageManager，欄位收進 CommitListState ([d44b86d](https://github.com/YSzEthan/serie-ys/commit/d44b86d2f5a438e69ae55fc406c8827b24de81c0))
* 移除圖片協議選擇入口，固定為文字模式 ([acaede1](https://github.com/YSzEthan/serie-ys/commit/acaede1f2dd77a6a9059b4af5588421034612dca)), closes [#17](https://github.com/YSzEthan/serie-ys/issues/17)

## [1.9.0](https://github.com/YSzEthan/serie-ys/compare/v1.8.0...v1.9.0) (2026-07-31)


### Features

* gh 預覽區 commit 記錄可用 z 鍵整體摺疊 ([ab0c37d](https://github.com/YSzEthan/serie-ys/commit/ab0c37de8e09ba99933363e2c6e25933f32a39d7))
* gh 預覽區分隔線依區段上色 ([74d3181](https://github.com/YSzEthan/serie-ys/commit/74d3181af5fde9f1fc660f7671bf79f280db8949))
* gh 預覽區改用 timelineItems，留言與 commit 依時間交錯顯示 ([6928e02](https://github.com/YSzEthan/serie-ys/commit/6928e02fa1f7add483cbb8647a7802a6d97cd53f))
* gh 預覽區顯示 PR 是否可以 merge ([f932c4a](https://github.com/YSzEthan/serie-ys/commit/f932c4a9bc8d08f3423af7cf92d99dfbce5b5919))
* 全畫面展開 GitHub emoji shortcode ([b2ae26d](https://github.com/YSzEthan/serie-ys/commit/b2ae26de105ca7c17a8ccc4d40964cee9dd8bd90))
* 分隔線改用粉彩色調（藍灰 146、綠灰 151） ([d57e539](https://github.com/YSzEthan/serie-ys/commit/d57e5392b156aadccad195155cc2bb4f3f73ff31))


### Bug Fixes

* fuzzy 搜尋 highlight 的索引錯位 ([026006a](https://github.com/YSzEthan/serie-ys/commit/026006a84635ed0ba04bc37111ac6227b6bc7606))
* gh 預覽區捲不到底，改由 Paragraph::scroll 處理捲動 ([dc38baa](https://github.com/YSzEthan/serie-ys/commit/dc38baad869d127836af4840d3ddf7e3a6bfe8a3))
* markdown renderer 濾除 bot 留言雜訊，表格改按實際寬度排版 ([3898be4](https://github.com/YSzEthan/serie-ys/commit/3898be4f803dccf50ab1f10d0e206c1bac568c75))
* suspend 期間收到 SIGTERM 不再拆掉外部程式的終端 ([b852ef3](https://github.com/YSzEthan/serie-ys/commit/b852ef3810a3347a11d870006694d7e17967309f))
* terminal 關閉後 event thread 空轉吃滿 CPU ([35a67af](https://github.com/YSzEthan/serie-ys/commit/35a67afa6c06442c284f5ba88a4630531ab42931))
* 大小寫不敏感搜尋的 highlight 標到隔壁的字 ([16e0ec4](https://github.com/YSzEthan/serie-ys/commit/16e0ec4da16e0cab8441245174c1ee4341b1ac6b))
* 帶 variation selector 的 emoji 讓 marquee 卡死並持續重繪 ([ce0a1b0](https://github.com/YSzEthan/serie-ys/commit/ce0a1b03a5f97167275acb63702c53f652875acd))


### Performance

* 搜尋時不再為每個 commit 重建 SearchMatcher ([47aeb9b](https://github.com/YSzEthan/serie-ys/commit/47aeb9b0b8d48d25ac7e1b34cfc786896ee8b5a9))


### Refactors

* gh 預覽內容改用 PreviewInput 統一輸入來源，comments 全面改名為 timeline ([c86087d](https://github.com/YSzEthan/serie-ys/commit/c86087d6d952bbb333c68b5adc5c86ad043eaa70))
* 搜尋路徑不再走 commit_quick_matches，欄位清單收成一份 ([59e7133](https://github.com/YSzEthan/serie-ys/commit/59e7133bd57f4abe75aab08927aefdceba7234d1))

## [1.8.0](https://github.com/YSzEthan/serie-ys/compare/v1.7.0...v1.8.0) (2026-07-29)


### Features

* commit list 新增一鍵回到 HEAD（.） ([cb8fadf](https://github.com/YSzEthan/serie-ys/commit/cb8fadf2eaa9e720777573bcd86a8ea39821a029))
* commit list 的 shift-j/shift-k 改為捲動圖表，並綁 e 開啟 git diff ([2976a9b](https://github.com/YSzEthan/serie-ys/commit/2976a9b8cea8a74f442897486db6c2fd21ed4cf9))


### Bug Fixes

* commit list「回到 HEAD」改為比照捲動 margin 移動，不再把 HEAD 硬拉到頂端 ([4d07837](https://github.com/YSzEthan/serie-ys/commit/4d0783765d1e44a906c0074261b3d971e7d0243b))

## [1.7.0](https://github.com/YSzEthan/serie-ys/compare/v1.6.1...v1.7.0) (2026-07-21)


### Features

* GitHub view 新增 draft PR 定案／打回草稿（shift-p） ([febebee](https://github.com/YSzEthan/serie-ys/commit/febebee25f2375ed2ac4b5509df5288686c66e33))
* GitHub view 的 PR 分頁支援 close/reopen（shift-x） ([47226b4](https://github.com/YSzEthan/serie-ys/commit/47226b40b4b0edd4f2db3ce5bad71ee41947fa38))


### Bug Fixes

* merged PR 按狀態切換鍵時補上提示 ([d0c724d](https://github.com/YSzEthan/serie-ys/commit/d0c724d3cc7a2c6e27e4cdcf856d4375d26bdd39))
* 鍵位說明與實作對齊，官網文件改由 in-app help 產生 ([362220c](https://github.com/YSzEthan/serie-ys/commit/362220c1a91fb5f6543cf5e63ae9374c69fd1634))

## [1.6.1](https://github.com/YSzEthan/serie-ys/compare/v1.6.0...v1.6.1) (2026-07-14)


### Bug Fixes

* GitHub view 重新整理時顯示 loading 指示器並修正卡死 ([7d85b01](https://github.com/YSzEthan/serie-ys/commit/7d85b01f6266c32f3f034b9e83219f1c4400133f))

## [1.6.0](https://github.com/YSzEthan/serie-ys/compare/v1.5.1...v1.6.0) (2026-07-11)


### Features

* Shift-C 改為複製 commit subject ([4d632a3](https://github.com/YSzEthan/serie-ys/commit/4d632a3b9500c6c8e39bc7252734e4d90aa11736))

## [1.5.1](https://github.com/YSzEthan/serie-ys/compare/v1.5.0...v1.5.1) (2026-07-06)


### Bug Fixes

* gh pr merge 選不刪除分支不再取消整個 merge ([29b2b3f](https://github.com/YSzEthan/serie-ys/commit/29b2b3f1428c7cfbe69ec9afbffbaeeb48ed93f9))

## [1.5.0](https://github.com/YSzEthan/serie-ys/compare/v1.4.0...v1.5.0) (2026-06-30)


### Features

* 新增 {{stash}} user command 變數 ([5f67b37](https://github.com/YSzEthan/serie-ys/commit/5f67b377195a0881faa7984df439077e9b1080e6))
* 新增 graph.row_image_width 設定（port 上游 [#156](https://github.com/YSzEthan/serie-ys/issues/156)） ([332c469](https://github.com/YSzEthan/serie-ys/commit/332c469815fa6377de7ec494088533834bf80850))


### Bug Fixes

* Detail view commit body 長文字 wrap 顯示 ([9528bbb](https://github.com/YSzEthan/serie-ys/commit/9528bbb383aed5c4d18fdb4912fc327bf7e424d4))
* Detail view commit subject 過長時跑馬燈不動 ([4564807](https://github.com/YSzEthan/serie-ys/commit/456480707e7cafd83e25b7487e85955fce69b62b))
* Detail view header / file tree 的 Span-aware wrap ([1b9ce94](https://github.com/YSzEthan/serie-ys/commit/1b9ce94554450db3b4f715971cd14d47c0733e9d))
* GitHub view text-mode graph 殘留與 tmux 內剪貼簿失效 ([5ec101e](https://github.com/YSzEthan/serie-ys/commit/5ec101e8ebd0259c965bb01053f28a16104fdd9c))
* GitHub view 在 tmux 內 #N 連結錯位至右側 ([705de05](https://github.com/YSzEthan/serie-ys/commit/705de05bde62921559a60eb1debbd947c7c6ae3d))
* GitHub view 重開後 state_filter 未還原為 closed/all ([cb4f72d](https://github.com/YSzEthan/serie-ys/commit/cb4f72d688b2bfe2ac25a4785bf637435f21ea9c))
* tmux nested popup OSC52 改為廣播到所有 client tty ([c37e0da](https://github.com/YSzEthan/serie-ys/commit/c37e0da3b760a6912e549a3874ad4f7c97d93b6f))
* 選取列背景色延伸至 graph 與 marker 欄 ([a5e2b97](https://github.com/YSzEthan/serie-ys/commit/a5e2b97cc691ffb4a5dd9dd6c5c126b17f0fb0ab))

## [1.4.0](https://github.com/YSzEthan/serie-ys/compare/v1.3.0...v1.4.0) (2026-05-12)


### Features

* GitHub view preview 顯示 issue/PR 留言 ([eb1e272](https://github.com/YSzEthan/serie-ys/commit/eb1e27211e6647091739876b954bb1383d856576))
* GitHub view 支援 `:` + 數字跳號到對應 issue/PR ([da68dd4](https://github.com/YSzEthan/serie-ys/commit/da68dd426d198a66d6e41f775288451614d3f1ec))

## [1.3.0](https://github.com/YSzEthan/serie-ys/compare/v1.2.1...v1.3.0) (2026-05-11)


### Features

* GitHub view 支援關閉與重新開啟 issue ([5641a05](https://github.com/YSzEthan/serie-ys/commit/5641a05c947366d6984e7c0a12f3d72e2eb18e8b))


### Bug Fixes

* Detail 高度上限與 scroll clamp 邊界修正 ([9f4fecc](https://github.com/YSzEthan/serie-ys/commit/9f4fecc5270dfea3a6e7f321216c91de6ae4865e))
* PR merge 選擇不刪 branch 時整個流程被取消，並新增衝突提醒 ([ea68f10](https://github.com/YSzEthan/serie-ys/commit/ea68f109cc3ce2e513548f0fb391889d801b185c))
* toggle_issue_state 鍵位由 x 改為 shift-x 避免與 fuzzy_toggle 衝突 ([1cd58cf](https://github.com/YSzEthan/serie-ys/commit/1cd58cf3b2a2f099a7fdc64857f9d60f4865af04))

## [1.2.1](https://github.com/YSzEthan/serie-ys/compare/v1.2.0...v1.2.1) (2026-05-03)


### Bug Fixes

* 互動狀態提示顏色由 DarkGray 改為 Yellow 增加辨識度 ([e24b2d9](https://github.com/YSzEthan/serie-ys/commit/e24b2d99d891654c778ca43b11eda3fd552fde34))

## [1.2.0](https://github.com/YSzEthan/serie-ys/compare/v1.1.0...v1.2.0) (2026-05-03)


### Features

* PR detail 顯示 merge target（base ← head ref） ([549e2d4](https://github.com/YSzEthan/serie-ys/commit/549e2d430832b22ff3ca3526c7a1263921abfffc))


### Bug Fixes

* 互動狀態提示顏色由 DarkGray 改為 Yellow 增加辨識度 ([8ec56fd](https://github.com/YSzEthan/serie-ys/commit/8ec56fdedd81e42c34b24d0c363c7390ca09b580))

## [1.1.0](https://github.com/YSzEthan/serie-ys/compare/v1.0.0...v1.1.0) (2026-05-03)


### Features

* detail 面板 commit subject 加入 marquee 跑馬燈 ([6761d9d](https://github.com/YSzEthan/serie-ys/commit/6761d9d51b32ce0b226bc2da3013ab86b91785b5))
* gh PR view 按 M 三階段 merge PR（merge/squash/rebase） ([6c678e9](https://github.com/YSzEthan/serie-ys/commit/6c678e9c0dcc94303e27fe9aace60dd15cc0a722))
* gh view Preview focus 支援 related-issues 狀態列快速選取 ([d1f3939](https://github.com/YSzEthan/serie-ys/commit/d1f3939c556d0953c0ad5b1e8eb4b5f0fa9f9483))
* GitHub issue/PR 清單 cursor 分頁載入（infinite scroll） ([aa61e61](https://github.com/YSzEthan/serie-ys/commit/aa61e61dbd203bc9aadbf4cbfa5e8cb878adcf6c))
* GitHub related-issues picker、-t 文字模式旗標、hint 提示色統一 ([0619336](https://github.com/YSzEthan/serie-ys/commit/0619336c89f0d35c44dbc3311bcecd7ff850a440))
* list view 按 d 刪除 local branch ([2541099](https://github.com/YSzEthan/serie-ys/commit/2541099dd771f0b0997ef377293cff207138e88b))
* 文字模式 uncommitted ◯ 對齊 HEAD column 並畫灰色連線 ([420b1e8](https://github.com/YSzEthan/serie-ys/commit/420b1e8e95cca5f7ba6aa1a874b061f436f5ec01))


### Bug Fixes

* git status 加 --untracked-files=all，避免新資料夾折疊成空 leaf ([1d1b1b1](https://github.com/YSzEthan/serie-ys/commit/1d1b1b17119a17ba29aeba1e35dd897e4f67c9ff))
* merge_pr keybind 改為 p，去除 shift 需求 ([a239b4e](https://github.com/YSzEthan/serie-ys/commit/a239b4e439be08f1fe2ca730dd82b26febe59161))
* merge_pr keybind 改為 shift-p，避免與 go_to_parent 衝突 ([9d8ad6e](https://github.com/YSzEthan/serie-ys/commit/9d8ad6ea7ab5730cc5f9c31c6bfcafa7507c8416))
* 移除 gh pr merge 不存在的 --yes flag ([38fc84d](https://github.com/YSzEthan/serie-ys/commit/38fc84deb1d6b3b548ee90c196f51372d04de703))
* 補強 merge PR 說明文字（? help 三階段描述、status hint 消歧義） ([44bac7a](https://github.com/YSzEthan/serie-ys/commit/44bac7a9f27f4a819ab290182c053af3058c8a94))
