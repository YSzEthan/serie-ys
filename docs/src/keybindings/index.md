# 快捷鍵

<!-- 由 `cargo test` 從 `src/view/help.rs` 產生，請勿手動編輯。 -->
<!-- 重新產生：UPDATE_KEYBINDINGS_DOC=1 cargo test -->

在應用程式中按 <kbd>?</kbd> 可隨時查看這份清單，且已套用你自己的覆寫設定。

以下是預設值，修改方式請參閱[自訂快捷鍵](./custom-keybindings.md)。

## 預設快捷鍵

### 共通

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Ctrl-c</kbd> | 強制離開 | `force_quit` |
| <kbd>q</kbd> | 離開（按兩次） | `quit` |
| <kbd>F1</kbd> <kbd>?</kbd> | 開啟說明 | `help_toggle` |
| <kbd>U</kbd> | 檢查更新 | `check_update` |

### 說明頁

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>F1</kbd> <kbd>?</kbd> <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Backspace</kbd> <kbd>Left</kbd> <kbd>h</kbd> | 關閉說明 | `help_toggle` `cancel` `close` `navigate_left` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 向下捲動 | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 向上捲動 | `navigate_up` `select_up` |

### Commit 清單

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Down</kbd> <kbd>j</kbd> | 向下移動 | `navigate_down` |
| <kbd>Up</kbd> <kbd>k</kbd> | 向上移動 | `navigate_up` |
| <kbd>i</kbd> | 跳到頂端 | `go_to_top` |
| <kbd>G</kbd> | 跳到底端 | `go_to_bottom` |
| <kbd>.</kbd> | 回到 HEAD | `go_to_head` |
| <kbd>J</kbd> | graph 向下捲動 | `select_down` |
| <kbd>K</kbd> | graph 向上捲動 | `select_up` |
| <kbd>m</kbd> | 選擇 parent commit | `go_to_parent` |
| <kbd>M</kbd> | 選擇 child commit | `go_to_child` |
| <kbd>Enter</kbd> <kbd>y</kbd> <kbd>Right</kbd> <kbd>l</kbd> | 顯示 commit 詳情 | `confirm` `navigate_right` |
| <kbd>Tab</kbd> | 開啟 refs 清單 | `ref_list` |
| <kbd>:</kbd> | 開始搜尋 | `search` |
| <kbd>'</kbd> | 開始過濾 | `filter` |
| <kbd>n</kbd> <kbd>Esc</kbd> | 取消搜尋／過濾 | `cancel` |
| <kbd>]</kbd> | 下一個符合項 | `go_to_next` |
| <kbd>[</kbd> | 上一個符合項 | `go_to_previous` |
| <kbd>x</kbd> | 切換模糊比對 | `fuzzy_toggle` |
| <kbd>Alt-c</kbd> | 切換忽略大小寫 | `ignore_case_toggle` |
| <kbd>Alt-t</kbd> | 切換比對欄位 | `target_toggle` |
| <kbd>c</kbd> | 複製 commit short hash | `short_copy` |
| <kbd>C</kbd> | 複製 commit subject | `full_copy` |
| <kbd>b</kbd> | 複製 branch 名稱（優先 local） | `branch_copy` |
| <kbd>B</kbd> | 複製 remote branch 名稱 | `full_branch_copy` |
| <kbd>v</kbd> | 複製 tag 名稱 | `tag_copy` |
| <kbd>t</kbd> | 在 commit 上建立 tag | `create_tag` |
| <kbd>Ctrl-t</kbd> | 刪除 commit 上的 tag | `delete_tag` |
| <kbd>d</kbd> | 刪除 commit 上的 local branch | `delete_ref` |
| <kbd>o</kbd> | 切換 remote refs | `remote_refs_toggle` |
| <kbd>w</kbd> | 切換精簡模式（只顯示分支與分岔處，窄螢幕自動開啟） | `condensed_toggle` |
| <kbd>g</kbd> | 開啟 GitHub issues/PRs | `github_toggle` |
| <kbd>f</kbd> | fetch 所有 remote | `fetch` |
| <kbd>p</kbd> | pull 目前 branch（只做 fast-forward） | `pull` |
| <kbd>P</kbd> | push 目前 branch（沒有 upstream 時一併建立） | `push` |
| <kbd>O</kbd> | 用瀏覽器開 repo 首頁（origin，或唯一的 remote） | `open_repo_web` |
| <kbd>Space</kbd> | checkout 選取的 commit/ref | `checkout` |
| <kbd>a</kbd> | 切換 commit 標記 | `mark_toggle` |
| <kbd>r</kbd> | 重新整理 | `refresh` |
| <kbd>/</kbd> | 開啟 Shell | `shell_toggle` |

### Commit 詳情

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Backspace</kbd> <kbd>Enter</kbd> <kbd>y</kbd> | 關閉 commit 詳情 | `cancel` `close` `confirm` |
| <kbd>u</kbd> | 切換詳情 pane | `detail_pane_toggle` |
| <kbd>Down</kbd> <kbd>j</kbd> | 向下捲動／Files pane 移動檔案游標 | `navigate_down` |
| <kbd>Up</kbd> <kbd>k</kbd> | 向上捲動／Files pane 移動檔案游標 | `navigate_up` |
| <kbd>J</kbd> | Files pane：diff 逐行下捲 | `select_down` |
| <kbd>K</kbd> | Files pane：diff 逐行上捲 | `select_up` |
| <kbd>Ctrl-d</kbd> | Files pane：diff 半頁下捲 | `half_page_down` |
| <kbd>Ctrl-u</kbd> | Files pane：diff 半頁上捲 | `half_page_up` |
| <kbd>]</kbd> | Files pane：跳到下一個 hunk | `go_to_next` |
| <kbd>[</kbd> | Files pane：跳到上一個 hunk | `go_to_previous` |
| <kbd>PageDown</kbd> <kbd>Ctrl-f</kbd> | Files pane：diff 整頁下捲 | `page_down` |
| <kbd>PageUp</kbd> <kbd>Ctrl-b</kbd> | Files pane：diff 整頁上捲 | `page_up` |
| <kbd>Right</kbd> <kbd>l</kbd> | 選擇較舊 commit | `navigate_right` |
| <kbd>Left</kbd> <kbd>h</kbd> | 選擇較新 commit | `navigate_left` |
| <kbd>m</kbd> | 選擇 parent commit | `go_to_parent` |
| <kbd>M</kbd> | 選擇 child commit | `go_to_child` |
| <kbd>c</kbd> | 複製 commit short hash | `short_copy` |
| <kbd>C</kbd> | 複製 commit subject | `full_copy` |
| <kbd>b</kbd> | 複製 branch 名稱（優先 local） | `branch_copy` |
| <kbd>B</kbd> | 複製 remote branch 名稱 | `full_branch_copy` |
| <kbd>v</kbd> | 複製 tag 名稱 | `tag_copy` |
| <kbd>o</kbd> | 切換 remote refs | `remote_refs_toggle` |
| <kbd>w</kbd> | 切換精簡模式（只顯示分支與分岔處，窄螢幕自動開啟） | `condensed_toggle` |
| <kbd>Tab</kbd> | 開啟 refs 清單 | `ref_list` |
| <kbd>g</kbd> | 開啟 GitHub issues/PRs | `github_toggle` |
| <kbd>F1</kbd> <kbd>?</kbd> | 開啟說明 | `help_toggle` |
| <kbd>a</kbd> | 切換 commit 標記 | `mark_toggle` |
| <kbd>O</kbd> | 用瀏覽器開 repo 首頁（origin，或唯一的 remote） | `open_repo_web` |
| <kbd>r</kbd> | 重新整理 | `refresh` |
| <kbd>/</kbd> | 開啟 Shell | `shell_toggle` |

### Refs 清單

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Tab</kbd> | 關閉 refs 清單 | `cancel` `ref_list` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 向下移動 | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 向上移動 | `navigate_up` `select_up` |
| <kbd>Right</kbd> <kbd>l</kbd> | 展開節點 | `navigate_right` |
| <kbd>Left</kbd> <kbd>h</kbd> | 收合節點／關閉 | `navigate_left` |
| <kbd>Space</kbd> | checkout 選取的 branch | `checkout` |
| <kbd>d</kbd> <kbd>Ctrl-t</kbd> | 刪除 ref | `delete_ref` `delete_tag` |
| <kbd>r</kbd> | 重新整理 | `refresh` |

### GitHub view

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>F1</kbd> <kbd>?</kbd> | 開啟說明 | `help_toggle` |
| <kbd>g</kbd> <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Backspace</kbd> | 關閉 GitHub view | `github_toggle` `cancel` `close` |
| <kbd>Tab</kbd> <kbd>Shift-Tab</kbd> | 切換 Issues → PRs → Branches → CI 分頁，Shift-Tab 反向，數字鍵 1~4 直接跳到對應分頁（Branches 列出 GitHub 上沒有 OPEN PR 的 branch 與行數差異；CI 監測 head branch 在本地的 open PR 的 CI 狀態） | `ref_list` `ref_list_prev` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 向下移動 | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 向上移動 | `navigate_up` `select_up` |
| <kbd>PageDown</kbd> <kbd>Ctrl-f</kbd> | 向下一頁 | `page_down` |
| <kbd>PageUp</kbd> <kbd>Ctrl-b</kbd> | 向上一頁 | `page_up` |
| <kbd>Ctrl-d</kbd> | 向下半頁 | `half_page_down` |
| <kbd>Ctrl-u</kbd> | 向上半頁 | `half_page_up` |
| <kbd>i</kbd> | 跳到頂端 | `go_to_top` |
| <kbd>G</kbd> | 跳到底端（或 `0`） | `go_to_bottom` |
| <kbd>Enter</kbd> <kbd>y</kbd> <kbd>Right</kbd> <kbd>l</kbd> | 預覽內容／切換 checkbox（Branches：Right/l 移到右側卡片，Enter 無作用；CI：Enter 開啟 PR 的 checks 頁，Right/l 移到右側卡片） | `confirm` `navigate_right` |
| <kbd>Left</kbd> <kbd>h</kbd> | 返回／取消（Branches、CI：移到左側卡片，不關閉） | `navigate_left` |
| <kbd>:</kbd> | 搜尋／輸入純數字跳到 #N | `search` |
| <kbd>'</kbd> | 過濾（Issues／PRs：切換狀態；Branches：依作者篩選） | `filter` |
| <kbd>"</kbd> | 依作者篩選（Issues／PRs／Branches） | `author_filter` |
| <kbd>c</kbd> | 複製 issue/PR URL（Branches：compare URL） | `short_copy` |
| <kbd>C</kbd> | 在瀏覽器開啟 issue/PR（Branches：開 PR 頁） | `full_copy` |
| <kbd>v</kbd> | 複製 issue/PR 編號（#N）（Branches：branch 名稱） | `tag_copy` |
| <kbd>u</kbd> | 開啟相關 issue/PR 選單 | `detail_pane_toggle` |
| <kbd>r</kbd> | 重新整理 | `refresh` |
| <kbd>f</kbd> | fetch 所有 remote（完成後重新載入 Branches） | `fetch` |
| <kbd>O</kbd> | 用瀏覽器開 repo 首頁（origin，或唯一的 remote） | `open_repo_web` |
| <kbd>/</kbd> | 開啟 Shell（{{number}} = 選取的 issue／PR 編號） | `shell_toggle` |
| <kbd>p</kbd> | merge PR：彈窗選擇合併方式與要刪除的 branch，再確認 | `merge_pr` |
| <kbd>X</kbd> | 關閉／重新開啟 issue 或 PR | `toggle_issue_state` |
| <kbd>P</kbd> | PR 標為可供 review／轉回 draft | `toggle_pr_draft` |
| <kbd>x</kbd> | 重跑 CI（CI 分頁，選擇只重跑失敗或全部） | `ci_rerun` |
| <kbd>z</kbd> | 展開／收合 commit log | `toggle_commit_log` |
| <kbd>t</kbd> | 切換 label 顯示名稱／色塊 | `toggle_label_mode` |

### 建立 Tag

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Enter</kbd> <kbd>y</kbd> | 確認建立 | `confirm` |
| <kbd>n</kbd> <kbd>Esc</kbd> | 取消並關閉 | `cancel` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>Up</kbd> <kbd>k</kbd> | 切換輸入欄位 | `navigate_down` `navigate_up` |
| <kbd>Right</kbd> <kbd>l</kbd> <kbd>Left</kbd> <kbd>h</kbd> | 切換 push 選項 | `navigate_right` `navigate_left` |

### 刪除 Tag

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Enter</kbd> <kbd>y</kbd> | 確認刪除 | `confirm` |
| <kbd>n</kbd> <kbd>Esc</kbd> | 取消並關閉 | `cancel` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 選擇下一個 tag | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 選擇上一個 tag | `navigate_up` `select_up` |
| <kbd>Right</kbd> <kbd>l</kbd> <kbd>Left</kbd> <kbd>h</kbd> | 切換「從 remote 刪除」 | `navigate_right` `navigate_left` |

### 刪除 Ref

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Enter</kbd> <kbd>y</kbd> | 確認刪除 ref | `confirm` |
| <kbd>n</kbd> <kbd>Esc</kbd> | 取消 | `cancel` |
| <kbd>Right</kbd> <kbd>l</kbd> <kbd>Left</kbd> <kbd>h</kbd> <kbd>Down</kbd> <kbd>j</kbd> | 切換是／否 | `navigate_right` `navigate_left` `navigate_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>Down</kbd> <kbd>j</kbd> | 移動游標（刪 remote branch 時選項目） | `navigate_up` `navigate_down` |

### User command

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Backspace</kbd> | 關閉 user command | `cancel` `close` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 向下捲動 | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 向上捲動 | `navigate_up` `select_up` |
| <kbd>PageDown</kbd> <kbd>Ctrl-f</kbd> | 向下一頁 | `page_down` |
| <kbd>PageUp</kbd> <kbd>Ctrl-b</kbd> | 向上一頁 | `page_up` |
| <kbd>Ctrl-d</kbd> | 向下半頁 | `half_page_down` |
| <kbd>Ctrl-u</kbd> | 向上半頁 | `half_page_up` |
| <kbd>i</kbd> | 跳到頂端 | `go_to_top` |
| <kbd>G</kbd> | 跳到底端 | `go_to_bottom` |
| <kbd>m</kbd> | 選擇 parent commit | `go_to_parent` |
| <kbd>M</kbd> | 選擇 child commit | `go_to_child` |
| <kbd>a</kbd> | 切換 commit 標記 | `mark_toggle` |
| <kbd>r</kbd> | 重新整理 | `refresh` |
| <kbd>Enter</kbd> <kbd>y</kbd> | 顯示 commit 詳情 | `confirm` |
| <kbd>F1</kbd> <kbd>?</kbd> | 開啟說明 | `help_toggle` |

### Shell

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>Enter</kbd> <kbd>y</kbd> | 執行指令 | `confirm` |
| <kbd>n</kbd> <kbd>Esc</kbd> | 關閉 Shell | `cancel` |

### Release Notes

| 按鍵 | 說明 | 設定鍵名 |
| --- | --- | --- |
| <kbd>q</kbd> | 離開（按兩次） | `quit` |
| <kbd>n</kbd> <kbd>Esc</kbd> <kbd>Backspace</kbd> <kbd>Left</kbd> <kbd>h</kbd> | 關閉 release notes | `cancel` `close` `navigate_left` |
| <kbd>Down</kbd> <kbd>j</kbd> <kbd>J</kbd> | 向下捲動 | `navigate_down` `select_down` |
| <kbd>Up</kbd> <kbd>k</kbd> <kbd>K</kbd> | 向上捲動 | `navigate_up` `select_up` |
| <kbd>PageDown</kbd> <kbd>Ctrl-f</kbd> | 向下一頁 | `page_down` |
| <kbd>PageUp</kbd> <kbd>Ctrl-b</kbd> | 向上一頁 | `page_up` |
| <kbd>Ctrl-d</kbd> | 向下半頁 | `half_page_down` |
| <kbd>Ctrl-u</kbd> | 向上半頁 | `half_page_up` |

## 寫死的按鍵

以下按鍵無法透過設定檔變更，因為它們屬於一次性的提示互動，不歸任何 view 的 keymap 管。

| 按鍵 | 出現位置 | 動作 |
| --- | ----- | ------ |
| <kbd>1</kbd>–<kbd>9</kbd> | Ref／checkout／相關／branch 選擇器 | 選第 n 項 |
| <kbd>f</kbd> | 刪除 branch 確認 | 強制刪除 |
| <kbd>Tab</kbd> <kbd>Shift-Tab</kbd> | 建立 Tag 對話框 | 在欄位間移動 |
| <kbd>Space</kbd> | 建立 Tag 對話框（checkbox） | 切換勾選狀態 |
| <kbd>↑</kbd> <kbd>↓</kbd> | Shell | 瀏覽指令歷史 |
| <kbd>PageUp</kbd> <kbd>PageDown</kbd> | Shell | 捲動輸出 pane |
