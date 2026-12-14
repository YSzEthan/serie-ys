# 設定檔格式

## 範例

```toml
[core.option]
order = "chrono"
graph_width = "auto"
compact = "auto"
condensed = "auto"
graph_style = "rounded"
initial_selection = "latest"
locale = "zh-tw"

[core.update]
mode = "check"
interval_hours = 6
auto_restart = "off"
release_notes = "on"
beta = "off"

[core.auto_fetch]
mode = "off"
interval_secs = 600

[core.fetch]
prune = "off"

[core.search]
ignore_case = false
fuzzy = false
target = "all"

[core.user_command]
tab_width = 4

[core.external]
clipboard = "Auto"

[core.shell]
# 不設就自動判斷：非 Windows 用 `$SHELL`（沒有就退回 `sh`），POSIX shell
# （sh/bash/zsh/dash/ksh/mksh/ash）額外帶 `-i` 讓內嵌命令列（`/`）吃得到
# `~/.zshrc`、`~/.bashrc` 裡定義的 alias／function；Windows 用 `cmd /C`。
# 若要自訂，最後一個元素必須是「接受一段指令字串」的旗標（POSIX 是
# `-c`）——`["zsh"]` 這種缺旗標的設定不會被驗證擋下，只會在執行時靜靜跑出
# 空輸出。
# command = ["zsh", "-i", "-c"]
#
# `-i` 會讓每次執行都重新跑一次 shell 的初始化（oh-my-zsh、powerlevel10k
# 這類框架實測約 0.6～1.2 秒），輸入列會顯示「running…」直到跑完。若要
# 加速，可以在 rc 檔開頭偵測 `SERIE_SHELL` 環境變數（內嵌命令列執行時一律
# 會設這個變數為 `1`）、及早 return 跳過主題／外掛：
#
#   if [[ -n $SERIE_SHELL ]]; then
#     source ~/dotfiles/.zsh/aliases/*.zsh
#     return
#   fi
#
# 限制：指令的 stdin 固定是 `/dev/null`，不支援互動式指令（`git add -p`、
# `git rebase -i`、不帶 `-m` 的 `git commit`）。輸出也不是連到 tty，git
# 預設不會上色，要顏色請用 `git -c color.ui=always ...`，或搭配上面的
# `SERIE_SHELL` 判斷在 rc 裡設 `CLICOLOR_FORCE=1`。背景工作（`cmd &`）會
# 讓面板等到它結束才收得到輸出。

[ui]
cursor_type = "Native"
refs_width = 26

[ui.pane_height]
detail = 20
diff = 20
user_command = 20

[ui.list]
columns = ["graph", "marker", "subject", "date", "name", "hash"]
subject_min_width = 20
date_format = "%Y-%m-%d"
date_width = 10
date_local = true
name_width = 20
scrolloff = 15
graph_edge_max_rows = 100
graph_max_width_percent = 50

[ui.detail]
date_format = "%Y-%m-%d %H:%M:%S %z"
date_local = true

[ui.github]
diff_stat_target = 10000
diff_stat_green_percent = 30
diff_stat_yellow_percent = 70
diff_stat_red_percent = 70
ci_interval_secs = 15

[color]
fg = "reset"
bg = "reset"
list_selected_fg = "white"
list_selected_bg = "dark-gray"
list_ref_paren_fg = "yellow"
list_ref_branch_fg = "green"
list_ref_remote_branch_fg = "red"
list_ref_tag_fg = "yellow"
list_ref_stash_fg = "magenta"
list_head_fg = "cyan"
list_subject_fg = "reset"
list_name_fg = "cyan"
list_hash_fg = "yellow"
list_date_fg = "magenta"
list_match_fg = "black"
list_match_bg = "yellow"
detail_label_fg = "reset"
detail_name_fg = "reset"
detail_date_fg = "reset"
detail_email_fg = "blue"
detail_hash_fg = "reset"
detail_ref_branch_fg = "green"
detail_ref_remote_branch_fg = "red"
detail_ref_tag_fg = "yellow"
detail_file_change_add_fg = "green"
detail_file_change_modify_fg = "yellow"
detail_file_change_delete_fg = "red"
detail_file_change_move_fg = "magenta"
diff_title_path_fg = "208"
diff_title_hunk_fg = "cyan"
ref_selected_fg = "white"
ref_selected_bg = "dark-gray"
help_block_title_fg = "green"
help_key_fg = "yellow"
virtual_cursor_fg = "reset"
status_input_fg = "reset"
status_input_transient_fg = "245"
status_interactive_fg = "yellow"
status_info_fg = "cyan"
status_success_fg = "green"
status_warn_fg = "yellow"
status_error_fg = "red"
divider_fg = "245"

[color.graph]
branches = [
  "#E06C76",
  "#98C379",
  "#E5C07B",
  "#61AFEF",
  "#C678DD",
  "#56B6C2",
]

[keybind]
# 詳見另一節「自訂快捷鍵」。
# ...
```

## 設定項目

### `core.option.order`

Commit 排序演算法。

- 型別：`string`（enum）
- 預設值：`chrono`
- 可選值：
  - `chrono`
  - `topo`

命令列參數指定的值優先。

### `core.option.graph_width`

圖形的每一欄佔用幾個終端字元格。精簡模式（手機版面）固定用 `auto`，不吃這個設定。

- 型別：`string`（enum）
- 預設值：`auto`
- 可選值：
  - `auto`
  - `double`
  - `single`

命令列參數指定的值優先。

### `core.option.compact`

緊湊模式：commit 的說明文字貼齊該列 graph 實際畫到的最右邊，不保留固定
留白，marker 欄也一併拿掉。精簡模式（手機版面）固定使用緊湊，不吃這個設定；
因此手機版面不會顯示 marker 欄（被標記的 commit 看不到標記符號）。

- 型別：`string`（enum）
- 預設值：`auto`
- 可選值：
  - `auto`：依終端機寬度決定
  - `on`
  - `off`

命令列參數指定的值優先。

### `core.option.condensed`

精簡模式：隱藏沒有 ref、位在一條直線中間的 commit，只留下 branch、tag、
HEAD 與分岔、匯合處，每一列改成只顯示 ref 標籤，並在右邊標出它底下被藏起來
的 commit 數。給手機 SSH 這類窄螢幕看 branch 的順序與關聯用。

- 型別：`string`（enum）
- 預設值：`auto`
- 可選值：
  - `auto`：終端機窄於 60 欄時開啟，寬度跨過 60 欄時自動切換
  - `on`
  - `off`

執行中可用 <kbd>w</kbd> 暫時切換；下次寬度跨過 60 欄時回到自動判斷。

### `core.option.graph_style`

Commit 圖形的邊線風格。

- 型別：`string`（enum）
- 預設值：`rounded`
- 可選值：
  - `rounded`
  - `angular`
  - `ascii`

命令列參數指定的值優先。

### `core.option.initial_selection`

啟動時初始選取的 commit。

- 型別：`string`（enum）
- 預設值：`latest`
- 可選值：
  - `latest`
  - `head`

命令列參數指定的值優先。

### `core.option.locale`

介面語言。`-h` 互動精靈的「介面語言」列會寫入這個鍵。

- 型別：`string`（enum）
- 預設值：`zh-tw`
- 可選值：
  - `zh-tw`（繁體中文）
  - `en`（English）

命令列參數指定的值優先。

以下內容**不會**跟著切換語言：`--whats-new` 與 release notes 的 CHANGELOG 內容、
設定檔內的註解、git／gh／作業系統回傳的錯誤原文、GitHub 上的 issue／PR 內容，
以及 clap 自帶的文字（`Usage:`、`Options:`、`[possible values: …]`、參數解析錯誤訊息）。

### `core.option.max_count`

要渲染的最大 commit 數量。

- 型別：`integer`
- 預設值：無（不限制，渲染全部 commit）

命令列參數指定的值優先。

### `core.update.mode`

自動更新檢查模式。

- 型別：`string`（enum）
- 預設值：`check`
- 可選值：
  - `off`：完全不自動檢查——手動的 <kbd>U</kbd> 鍵／`-U` 不受影響
  - `check`：查到新版問 y/n
  - `auto`：查到新版就直接下載替換，不問

命令列參數指定的值優先。

### `core.update.interval_hours`

自動更新的檢查間隔（小時），啟動時查一次、之後持續運作期間每隔這個時間再查一次。

- 型別：`integer`
- 預設值：`6`
- 可選範圍：`1`–`48`

命令列參數指定的值優先。

### `core.update.auto_restart`

更新完成後是否自動重啟（TUI）／開啟新版（CLI），不再詢問。

開啟時另外會每 30 秒檢查磁碟上的執行檔是不是被別的 ysgit 實例或手動部署
換掉了；換掉、寫入完整、且確認可執行，就在使用者閒置時自動接上新版。這
個檢查跟 `core.update.mode` 無關，即使設成 `off` 也一樣會接上。

- 型別：`string`（enum）
- 預設值：`off`
- 可選值：
  - `off`
  - `on`

命令列參數指定的值優先。

### `core.update.release_notes`

版本變了（或全新安裝）、第一次啟動時是否自動跳出該版的 release notes。
內容取自內嵌的 `CHANGELOG.md`，不連網、不受 `YSGIT_NO_UPDATE_CHECK`
影響。`--whats-new` 可以隨時手動查看目前版本的內容，不受這個設定限制。

- 型別：`string`（enum）
- 預設值：`on`
- 可選值：
  - `off`
  - `on`

命令列參數指定的值優先。

### `core.update.beta`

更新檢查是否接受測試版。測試版是 `dev` 分支每次 merge 後自動發的
pre-release（版號形如 `4.12.2-beta.7`）；關閉時只看正式版。正式版發佈後
版號較大，會自然取代測試版。

- 型別：`string`（enum）
- 預設值：`off`
- 可選值：
  - `off`
  - `on`

命令列參數指定的值優先。

### `core.auto_fetch.mode`

背景定期偵測 git remote 是否有新內容，有就自動 `git fetch --all`（是否多帶
`--prune` 見 [`core.fetch.prune`](#corefetchprune)）。只更新
remote-tracking refs（例如 `origin/main`），本地 branch 一律不動——不
merge、不 rebase、不 fast-forward。偵測方式是逐一比對每個 remote 的
`git ls-remote --heads --tags` 輸出，不打 GitHub API，`upstream` 這類非
GitHub remote 一樣顧到。

- 型別：`string`（enum）
- 預設值：`off`
- 可選值：
  - `off`
  - `on`

命令列參數指定的值優先。

### `core.auto_fetch.interval_secs`

自動 fetch 的輪詢間隔（秒）。

- 型別：`integer`
- 預設值：`600`
- 可選範圍：`30`–`3600`

命令列參數指定的值優先。

### `core.fetch.prune`

`git fetch --all` 要不要多帶 `--prune`，手動 fetch（`f` 鍵）與上面的
auto-fetch 共用同一個設定。

`off` 不等於「保證不 prune」：只是不多傳任何 prune 相關旗標，實際會不會
prune 仍然交給你自己的 git `fetch.prune`／`remote.<name>.prune` 設定決定
——這樣沒有動過這個開關的人，手動 `f` 的行為完全不受影響。

`p`（`git pull --ff-only`）不受這個設定影響，它的 fetch 階段照你自己的 git
`fetch.prune` 設定。

- 型別：`string`（enum）
- 預設值：`off`
- 可選值：
  - `off`
  - `on`

命令列參數指定的值優先。

### `core.search.ignore_case`

啟動時是否啟用忽略大小寫。執行中可用 `ignore_case_toggle`（預設 <kbd>Alt-c</kbd>）
切換，切換結果會沿用到之後的搜尋，不會被這裡的設定值覆蓋。

- 型別：`boolean`
- 預設值：`false`

### `core.search.fuzzy`

啟動時是否啟用模糊比對。執行中可用 `fuzzy_toggle`（預設 <kbd>x</kbd>）切換，切換
結果會沿用到之後的搜尋，不會被這裡的設定值覆蓋。

- 型別：`boolean`
- 預設值：`false`

### `core.search.target`

啟動時要限定搜尋比對哪個欄位。執行中可用 `target_toggle`（預設 <kbd>Alt-t</kbd>）
循環切換（all → subject → author → hash → ref → all），切換結果會沿用到之後的
搜尋，不會被這裡的設定值覆蓋。

這個設定只影響 **search** 的啟動預設值；filter 的比對欄位一律從 `all` 開始（比照
filter 的 `ignore_case`/`fuzzy` 沒有對應 config 可設定的既有設計），只能在按下
`filter`（預設 <kbd>'</kbd>）進入過濾輸入模式後，用同一個 `target_toggle` 鍵切換。

- `target=hash` 比對的是 short hash，貼上完整的 40 字元 hash 搜不到。
- filter 模式預設同時啟用 fuzzy，`target=hash` 配 fuzzy 對一段 7 字元的十六進位
  字串幾乎什麼都命中，過濾效果會不明顯。

- 型別：`string`（enum）
- 預設值：`all`
- 可選值：
  - `all`
  - `subject`
  - `author`
  - `hash`
  - `ref`

### `core.user_command.commands_{n}`

執行外部指令的指令定義。

可以用 `commands_{n}` 的格式指定多組。詳情請參閱另一節[使用者自訂指令](../features/user-command.md)。

- 型別：`object`
- 欄位：
  - `name`：`string` —— 指令名稱。
  - `type`：`string`（enum）—— 指令型別。
    - 預設值：`inline`
    - 可選值：
      - `inline`：在使用者自訂指令視圖中顯示輸出。
      - `silent`：在背景執行，不開啟視圖。
      - `suspend`：暫停應用程式後執行，適合互動式指令。
  - `commands`：`array of strings` —— 指令與其引數。
  - `refresh`：`boolean` —— 執行後是否重新載入儲存庫並更新畫面。僅 `silent` 與 `suspend` 可用。
    - 預設值：`false`
- 範例：
  - `commands_1 = { name = "git diff", commands = ["git", "--no-pager", "diff", "--color=always", "{{first_parent_hash}}", "{{target_hash}}"]}`
  - `commands_2 = { name = "delete branch", type = "silent", commands = ["git", "branch", "-D", "{{branches}}"], refresh = true }`
  - `commands_3 = { name = "amend commit", type = "suspend", commands = ["git", "commit", "--amend"], refresh = true }`

### `core.user_command.tab_width`

使用者自訂指令輸出中，tab 展開成幾個空白。

- 型別：`u16`
- 預設值：`4`

### `core.external.clipboard`

複製操作使用的剪貼簿方式。

- 型別：`object`（enum）
- 預設值：`Auto`
- 可選值：
  - `Auto`：使用預設剪貼簿函式庫（`arboard`）。在 SSH（`$SSH_CONNECTION` 或 `$SSH_TTY`）、tmux（`$TMUX`）、herdr（`$HERDR_ENV`）或 hc（`$HC_TERMINAL_ID`）裡會改用 `Osc52`，讓複製結果進到**本機**剪貼簿，而不是遠端主機的剪貼簿。
  - `Osc52`：一律對 stdout 送出 OSC 52 終端跳脫序列；支援的終端機（iTerm2、Kitty、WezTerm、foot、開了 `set-clipboard on` 的 tmux 等）會把文字寫入本機剪貼簿。不需要 X11 forwarding 就能透過 SSH 運作。
  - `{ Custom = { commands = ["..."] } }`：使用自訂指令，文字透過 stdin 傳入。
    - `commands`：`array of strings` —— 指令與其引數。
- 範例：
  - `clipboard = "Auto"`
  - `clipboard = "Osc52"`
  - `clipboard = { Custom = { commands = ["wl-copy"] } }`
  - `clipboard = { Custom = { commands = ["xclip", "-selection", "clipboard"] } }`

`Osc52` 的注意事項：

- tmux：3.3 以後 `allow-passthrough` 預設關閉，需要在 `~/.tmux.conf` 加上 `set -g allow-passthrough on`。若你已經設了 `set -g set-clipboard on`，tmux 會自行處理 OSC 52，不需要 passthrough。
- herdr：0.9.3 實測會把 pane 送出的 OSC 52 轉發到本機剪貼簿，連到遠端機器的 pane 也一樣。hc 0.1.23 實測相同。
- 多工器或終端機沒有轉發 OSC 52 時，`Auto` 沒有辦法退回 `arboard`，請改用 `Custom`（例如 `pbcopy`、`wl-copy`）。
- 不支援的終端機會靜默忽略這個序列（不會有錯誤訊息），但這仍然好過以往那種複製到錯誤主機剪貼簿的行為。

### `ui.cursor_type`

輸入欄位中游標的顯示方式。

- 型別：`object`（enum）
- 預設值：`Native`
- 可選值：
  - `Native`：使用終端機原生游標。
  - `{ Virtual = "|" }`：使用指定字串當作虛擬游標。
    - 值：`string` —— 用來顯示虛擬游標的字串。

### `ui.refs_width`

Refs 清單區域的寬度。

- 型別：`u16`
- 預設值：`26`

### `ui.pane_height.detail`

Commit 詳情區域的高度。

- 型別：`u16`
- 預設值：`20`

### `ui.pane_height.diff`

Commit 詳情中，選取檔案後底部單一檔案 diff 區域的高度。詳情請參閱另一節
[在 Detail view 中檢視檔案 diff](../features/file-diff.md)。

- 型別：`u16`
- 預設值：`20`

### `ui.pane_height.user_command`

使用者自訂指令區域的高度。

- 型別：`u16`
- 預設值：`20`

### `ui.list.columns`

Commit 清單中各欄的順序與顯示與否。

- 型別：`array of strings`（enum）
- 預設值：`["graph", "marker", "subject", "date", "name", "hash"]`
- 可選值：
  - `graph`
  - `marker`
  - `subject`
  - `name`
  - `hash`
  - `date`

### `ui.list.subject_min_width`

Commit 清單中 subject 的最小寬度。

- 型別：`u16`
- 預設值：`20`

### `ui.list.date_format`

Commit 清單中 author date 的日期格式。

- 型別：`string`
- 預設值：`"%Y-%m-%d"`

格式字串會直接交給 [Jiff 的 `strftime` formatter](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html)，無效的格式會在載入設定時報錯。

### `ui.list.date_width`

Commit 清單中 author date 的寬度。

- 型別：`u16`
- 預設值：`10`

### `ui.list.date_local`

Commit 清單中的 author date 是否以本地時區顯示。

- 型別：`boolean`
- 預設值：`true`

### `ui.list.name_width`

Commit 清單中 author name 的寬度。

- 型別：`u16`
- 預設值：`20`

### `ui.list.scrolloff`

游標與 commit 清單上下緣至少保留的列數，清單頭尾不強制留邊（沒有更多內容
可留）。實際生效值不超過清單高度的一半。上下移動（含 shift-j/k 單列捲動）、
跳轉（搜尋 n/N、refs、HEAD）與 refresh 還原視角都會套用。

- 型別：`u16`
- 預設值：`15`

### `ui.list.graph_edge_max_rows`

超寬 graph 的長線截斷：線長（child 到 parent 相隔的列數）超過這個值，就在
child 下方畫 `↓`、parent 上方畫 `↑`，中間不畫；HEAD 的 first-parent 鏈不截斷。
只在還沒截斷的圖寬超過 64 條 lane 時啟用，一般 repo 的畫面完全不受影響。

- 型別：`usize`
- 預設值：`100`
- 最小值：`3`

merge 密集的 repo（例如 linux）改用 `--order topo`，圖寬約只有預設排序的 1/3。

### `ui.list.graph_max_width_percent`

長線截斷啟用時，graph 欄最多佔清單寬度的百分比。精簡模式（手機版面）固定
用 40%，不吃這個設定。超出的 lane 收進最後一欄的溢位欄：顯示 `…`，或顯示落在溢位範圍的 commit 的 dot。

- 型別：`u16`
- 預設值：`50`
- 範圍：`10`～`100`

### `ui.github.diff_stat_target`

GitHub view 的 PR 變更行數目標數。`base ← head` 那一列與 branches 卡片顯示
`+新增 -刪除 =總和 Δ差值`，其中 `Δ` 是目標數減總和。`Δ` 的顏色依已用比例
（總和 ÷ 目標）決定，門檻見下面三個設定。

- 型別：`u32`
- 預設值：`10000`
- 最小值：`1`

### `ui.github.diff_stat_green_percent`／`diff_stat_yellow_percent`／`diff_stat_red_percent`

`Δ` 顏色的三個門檻（單位 %），依固定順序判斷，符合第一個就停：

1. 已用比例 `<` `diff_stat_green_percent` → 綠色
2. `<` `diff_stat_yellow_percent` → 黃色
3. `≥` `diff_stat_red_percent` → `=總和` 與 `Δ` 紅色加粗，提醒這個 PR 該拆分
4. 其餘 → 白色，也就是 `[yellow, red)` 區間

預設 `30`／`70`／`70`，所以預設沒有白色；把紅色門檻調高才會出現白色區間。
不檢查三者的大小關係，`red` 小於 `yellow` 時紅色會被黃色搶先。舊版「總和達到目標才紅」
對應 `diff_stat_red_percent = 100`。

- 型別：`u16`
- 預設值：`30`／`70`／`70`
- 範圍：`0`～`1000`

### `ui.github.ci_interval_secs`

GitHub view 的 CI 監測 tab 輪詢間隔，單位秒。CI tab 開著時，每隔這段時間重新
列出 open PR，只重抓 CI 還在跑（或剛 push／新增）的那幾個。太小會很快用掉
GitHub API 的 rate limit，所以超出範圍時載入設定會直接報錯，不會悄悄調整。

- 型別：`u64`
- 預設值：`15`
- 範圍：`5`～`300`

命令列參數 `--github-ci-interval` 指定的值優先。

### `ui.detail.date_format`

Commit 詳情中 author／committer date 的日期格式。

- 型別：`string`
- 預設值：`"%Y-%m-%d %H:%M:%S %z"`

格式字串會直接交給 [Jiff 的 `strftime` formatter](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html)，無效的格式會在載入設定時報錯。

### `ui.detail.date_local`

Commit 詳情中的 author／committer date 是否以本地時區顯示。

- 型別：`boolean`
- 預設值：`true`

### `color`

應用程式各元素的顏色。

註：圖形的顏色是用 `[color.graph]` 指定的（見下一節）。

- 型別：`string`
- 預設值：見上方範例

顏色可以用以下任一種格式指定：

- ANSI 顏色名稱
  - `"red"`、`"bright-blue"`、`"light-red"`、`"reset"` 等
- 8-bit（256 色）索引值
  - `"34"`、`"128"`、`"255"` 等
- 24-bit true color 十六進位碼
  - `"#abcdef"` 等

### `color.graph.branches`

Commit 圖形使用的顏色陣列。

- 型別：`array of strings`
- 預設值：
  - `"#E06C76"`
  - `"#98C379"`
  - `"#E5C07B"`
  - `"#61AFEF"`
  - `"#C678DD"`
  - `"#56B6C2"`

顏色須以 `#RRGGBB` 或 `#RRGGBBAA` 格式指定。`AA`（alpha）仍會做 hex 格式檢查，但數值會被丟棄 —— 圖形改用文字繪製後就沒有任何消費者需要 alpha 了。

> `color.graph` 底下**只有** `branches` 一個鍵。舊版的 `edge` 與 `background` 已隨圖片渲染路徑一起移除，留在設定檔裡會被 schema 判定為非法。

### `keybind`

應用程式中各個動作的快捷鍵。

詳情請參閱另一節[自訂快捷鍵](../keybindings/custom-keybindings.md)。
