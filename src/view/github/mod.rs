mod branches;
mod ci;
mod event;
mod preview;
mod render;
mod timeline;

use rust_i18n::t;
use std::{
    borrow::Cow,
    cell::Cell,
    time::{Duration, Instant},
};

use ratatui::{layout::Rect, style::Color, text::Line};
use rustc_hash::{FxHashMap, FxHashSet};
use tui_input::Input;

use crate::{
    event::{AppEvent, Sender, UserEvent},
    github::{
        CheckState, CheckboxItem, CiEntry, CiState, GhBranch, GhIssue, GhItemKind, GhPullRequest,
        GhTimelinePage, GitHubData, PrDraftAction, RerunScope, StateAction, StateFilter,
        CI_BATCH_SIZE,
    },
    view::View,
    widget::{h, HintSpec},
};

use event::next_author;
use preview::{PreviewCache, PreviewInput, SelectedItem, SelectedItemExtra};
pub(crate) use timeline::DiffStatThresholds;
use timeline::{TimelineEntry, TimelineLoad};

/// 列表上顯示黃色、值得重抓的 PR。
fn is_open_pending(pr: &GhPullRequest) -> bool {
    pr.state == "OPEN" && pr.ci == Some(CheckState::Pending)
}

const PREFETCH_THRESHOLD: usize = 5;
const TIMELINE_LOAD_MORE_THRESHOLD: usize = 5;
/// 選取停住多久才真的送 timeline 請求；按住 `j` 滑過去的項目不必各打一次 API。
/// 由 100ms 的 Tick 輪詢，實際延遲是 150～250ms。
const TIMELINE_DEBOUNCE: Duration = Duration::from_millis(150);
/// 重跑 CI 之後的觀察期：期間該 PR 不論狀態都重抓，直到看到 Pending。rerun 後
/// 新的 check 可能還沒建立，這時抓到的還是舊的 Failed，沒有觀察期就會永久釘住。
const CI_RERUN_OBSERVE: Duration = Duration::from_secs(60);

/// 分隔線關閉的是 timeline 的哪個區段。線條顏色由分隔線*之前*的內容決定，
/// 不是後面的——由上往下讀時，那才是眼睛在捲動時需要的上下文；標籤文字
/// 則寫出*後面*是什麼，用後面那個區段自己的顏色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Body,
    Comment,
    Commit,
    Ci,
    Review,
}

impl Section {
    /// 用 Indexed 而非 Rgb，讓這些顏色在不支援 truecolor 的終端機上也能顯示。
    fn color(self) -> Color {
        match self {
            Section::Body => Color::Indexed(146),    // 粉藍灰 (#afafd7)
            Section::Comment => Color::Indexed(151), // 粉綠灰 (#afd7af)
            Section::Commit => Color::Indexed(186),  // 粉黃灰 (#d7d787)
            Section::Ci => Color::Indexed(152),      // 粉青灰 (#afd7d7)
            Section::Review => Color::Indexed(181),  // 粉紅灰 (#d7afaf)
        }
    }

    fn label(self) -> Cow<'static, str> {
        match self {
            Section::Body => t!("github.section.body"),
            Section::Comment => t!("github.section.comment"),
            Section::Commit => t!("github.section.commit"),
            Section::Ci => t!("github.section.ci"),
            Section::Review => t!("github.section.review"),
        }
    }

    /// `self` 是分隔線上方的區段，`next` 是下方的。
    fn divider(self, next: Section, width: usize) -> Line<'static> {
        super::markdown::labeled_rule(width, &next.label(), self.color(), next.color())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GitHubTab {
    Issues,
    PullRequests,
    Branches,
    Ci,
}

impl GitHubTab {
    /// Branches、CI 沒有 issue／PR 那套 timeline、分頁，所以沒有 kind。
    fn kind(self) -> Option<GhItemKind> {
        match self {
            GitHubTab::Issues => Some(GhItemKind::Issue),
            GitHubTab::PullRequests => Some(GhItemKind::PullRequest),
            GitHubTab::Branches | GitHubTab::Ci => None,
        }
    }

    /// 數字鍵 1~4 對應的分頁，順序同畫面上的 tab 列。
    fn from_digit(c: char) -> Option<GitHubTab> {
        match c {
            '1' => Some(GitHubTab::Issues),
            '2' => Some(GitHubTab::PullRequests),
            '3' => Some(GitHubTab::Branches),
            '4' => Some(GitHubTab::Ci),
            _ => None,
        }
    }

    /// Tab 鍵的循環順序：Issues → PRs → Branches → CI → Issues。
    fn next(self) -> GitHubTab {
        match self {
            GitHubTab::Issues => GitHubTab::PullRequests,
            GitHubTab::PullRequests => GitHubTab::Branches,
            GitHubTab::Branches => GitHubTab::Ci,
            GitHubTab::Ci => GitHubTab::Issues,
        }
    }

    /// Shift-Tab 的反向順序：Issues → CI → Branches → PRs → Issues。
    fn prev(self) -> GitHubTab {
        match self {
            GitHubTab::Issues => GitHubTab::Ci,
            GitHubTab::PullRequests => GitHubTab::Issues,
            GitHubTab::Branches => GitHubTab::PullRequests,
            GitHubTab::Ci => GitHubTab::Branches,
        }
    }

    /// 多欄固定高度卡片的分頁（沒有 preview，左右鍵橫向移動）。
    fn is_card_tab(self) -> bool {
        matches!(self, GitHubTab::Branches | GitHubTab::Ci)
    }
}

#[derive(Debug)]
struct TaskListPanel {
    number: u64,
    kind: GhItemKind,
    items: Vec<CheckboxItem>,
    original_checked: Vec<bool>,
    selected: usize,
}

/// 滑鼠可以點的東西。由 `render` 邊畫邊登記進 `GitHubView::click_hits`，
/// 點擊只查表，不在事件端重算版面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickTarget {
    Tab(GitHubTab),
    /// 清單列或卡片，值是「可視索引」（篩選後的位置，等同 `selected_index`）。
    Item(usize),
    /// 清單底部的「more…」列。
    LoadMore,
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GitHubFocus {
    List,
    Preview,
    Prompt,
    CheckboxEdit,
}

#[derive(Debug, Default)]
enum LoadState {
    #[default]
    Idle,
    Loading,
    Error(String),
}

/// GitHub 模式列表狀態與 labels 的顯示方式，`t` 切換。預設是色塊（狀態 `[▮]`、
/// label 一格一個），讓標題有更多空間，代價是看不到文字——preview 永遠顯示完整
/// 名稱，不受這個設定影響。
///
/// 由 `UserEvent::ToggleLabelMode` 觸發，預設鍵 `t`——跟 commit 清單的
/// `create_tag` 同鍵，不衝突：兩者分屬不同畫面（見 `KeyScope`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LabelMode {
    Names,
    #[default]
    Swatches,
}

#[derive(Debug)]
pub struct GitHubView<'a> {
    before: View<'a>,

    focus: GitHubFocus,

    active_tab: GitHubTab,
    issues: Vec<GhIssue>,
    pull_requests: Vec<GhPullRequest>,
    selected_index: usize,
    offset: usize,
    height: usize,

    preview_offset: usize,

    search_input: Input,
    /// 最近一次被清掉的非空查詢字串，在 prompt 空白時再按搜尋鍵可還原
    last_search: String,
    filtered_issue_indices: Vec<usize>,
    filtered_pr_indices: Vec<usize>,
    filtered_branch_indices: Vec<usize>,
    filtered_ci_indices: Vec<usize>,

    /// Branches 分頁的資料與載入狀態，獨立於 issue／PR（見 `AppEvent::LoadGitHubBranches`）。
    /// `branches_loaded` 為 false 表示還沒成功載入過，第一次切進分頁時才送請求。
    branches: Vec<GhBranch>,
    branches_truncated: bool,
    branches_loaded: bool,
    branches_load: LoadState,
    /// 載入途中又收到重載要求（例如 fetch 剛完成）：進行中的那次可能已讀到 fetch 前
    /// 的本機狀態，結果回來後要再跑一次，不能丟掉。
    branches_reload_pending: bool,
    /// 各分頁的作者篩選（`"` 循環切換，Branches 也可用 `'`）；`None` 是所有作者。
    /// 獨立於搜尋字串，各分頁各自保存。
    issues_author: Option<String>,
    prs_author: Option<String>,
    branches_author: Option<String>,
    /// CI 分頁：open 且 head branch 在本地的 PR 與它們的 check。只活在 view 裡，
    /// 關閉 view 即丟棄（見 `github::load_ci` 的流程說明）。
    ci: Vec<CiEntry>,
    ci_load: LoadState,
    /// 下一次輪詢的時間；`None` = 已送出請求（或還沒進過 CI 分頁），等回應再排。
    ci_due: Option<Instant>,
    ci_in_flight: bool,
    /// `r`、重跑後遞增，讓舊回應不能覆蓋較新的狀態。
    ci_generation: u64,
    /// `r`：下一次載入不帶快取，整批重抓。
    ci_refetch_all: bool,
    /// 重跑觀察期：(PR 編號, 結束時間)，見 `CI_RERUN_OBSERVE`。
    ci_observe: Vec<(u64, Instant)>,
    /// `ui.github.ci_interval_secs`（已合併 CLI），輪詢間隔。
    ci_interval: Duration,
    /// 內容區寬度，`render` 記錄；卡片欄數由它決定，導覽（上下移動、捲動）要用。
    width: usize,

    state_filter: StateFilter,

    task_panel: Option<TaskListPanel>,

    load_state: LoadState,

    flash_message: Option<(String, bool)>,

    /// 渲染時的溢出旗標（選取列的 title+author 寬度超過可用空間）。
    /// App 讀取這個值來決定要不要跳動 `marquee_frame`。
    selected_row_overflows: Cell<bool>,

    issues_next_cursor: Option<String>,
    prs_next_cursor: Option<String>,
    loading_more: bool,
    request_generation: u64,

    pending_jump: Option<u64>,

    timeline: FxHashMap<(GhItemKind, u64), TimelineEntry>,
    /// PR 編號 → 最後一個查它 CI 的首頁請求（以該請求的選取 PR 編號識別）。
    /// 不同項目的請求可能查到同一列，較舊的回應晚到時不能採用。
    ci_requested: FxHashMap<u64, u64>,
    /// 選取變動後排定的 timeline 請求時間，由 `on_tick` 到期時送出。
    timeline_due: Option<Instant>,
    last_preview_len: usize,

    /// 在 preview 能顯示的任何就地編輯時遞增——目前是 body 取代與批次重新
    /// 載入。`set_pr_draft_flag` 刻意不遞增，因為 `is_draft` 從未傳到
    /// `build_preview_content`；等哪天 preview 開始顯示 draft 狀態，這點就要改。
    body_rev: u64,
    preview_cache: PreviewCache,
    /// Preview 內容高度，由 `render_preview` 記錄。捲動處理函式直接用這個值，
    /// 不會從 `height` 重新推算。
    preview_height: usize,
    /// 滑鼠命中表：上一幀畫出來的可點區域。`render` 開頭清空，tab、清單列、
    /// 卡片、preview 各自在畫的時候登記。
    click_hits: Vec<(Rect, ClickTarget)>,
    /// 滾輪捲動用：上一幀清單（Issues／PRs）或卡片區（Branches／CI）的範圍。
    /// `scroll_rows` 是清單一屏的列數（已扣掉 more… 那列），只有清單用；卡片
    /// 的一屏列數走 `branch_visible_rows()`，跟 `adjust_branch_scroll` 同源。
    /// `render` 開頭清成空，沒畫清單的畫面（載入中、空清單）不會命中。
    scroll_area: Rect,
    scroll_rows: usize,
    /// commit／CI 區塊是逐筆顯示還是收合成單一摘要列，預設收合。全有全無
    /// （`z` 切換整個區塊），不是逐筆切換。
    expand_commits: bool,
    /// labels 顯示名稱還是色塊，`t` 切換（`ToggleLabelMode`，見上面
    /// `LabelMode` 的註解）。session 內由 `App::github_label_mode` 保存
    /// （關掉 GitHub 模式再開仍維持），重啟 serie 回預設。
    label_mode: LabelMode,
    /// `ui.github.diff_stat_*`，PR 變更行數 `Δ` 的目標數與顏色門檻。由
    /// `View::of_github` 從 `AppContext` 帶入，view 存活期間不變。
    diff_stat_thresholds: DiffStatThresholds,

    tx: Sender,
}

impl<'a> GitHubView<'a> {
    /// 窄螢幕（手機）排版。還沒 render 過（寬度 0）不算窄。
    pub(super) fn is_narrow(&self) -> bool {
        self.width != 0 && u16::try_from(self.width).is_ok_and(crate::is_narrow)
    }

    /// 搜尋 prompt 開著時，按鍵是文字輸入，`App` 要當輸入模式處理。
    pub fn is_prompt_focused(&self) -> bool {
        self.focus == GitHubFocus::Prompt
    }

    /// 一律從 Loading 起跳：唯一呼叫者 `App::open_github` 開 view 時必定
    /// 送出 refresh，帶快取重開也一樣。
    pub fn new(before: View<'a>, data: GitHubData, tx: Sender) -> GitHubView<'a> {
        GitHubView {
            before,
            focus: GitHubFocus::List,
            active_tab: GitHubTab::Issues,
            issues: data.issues,
            pull_requests: data.pull_requests,
            selected_index: 0,
            offset: 0,
            height: 0,
            preview_offset: 0,
            search_input: Input::default(),
            last_search: String::new(),
            filtered_issue_indices: Vec::new(),
            filtered_pr_indices: Vec::new(),
            filtered_branch_indices: Vec::new(),
            filtered_ci_indices: Vec::new(),
            ci: Vec::new(),
            ci_load: LoadState::Idle,
            ci_due: None,
            ci_in_flight: false,
            ci_generation: 0,
            ci_refetch_all: false,
            ci_observe: Vec::new(),
            ci_interval: Duration::from_secs(
                crate::config::UiGithubConfig::default().ci_interval_secs,
            ),
            branches: Vec::new(),
            branches_truncated: false,
            branches_loaded: false,
            // 開 view 時 `App::open_github` 會同時送出 `LoadGitHubBranches`，所以
            // 一律從 Loading 起跳（跟 `load_state` 同理）。
            branches_load: LoadState::Loading,
            branches_reload_pending: false,
            issues_author: None,
            prs_author: None,
            branches_author: None,
            width: 0,
            state_filter: data.state_filter,
            task_panel: None,
            load_state: LoadState::Loading,
            flash_message: None,
            selected_row_overflows: Cell::new(false),
            issues_next_cursor: data.issues_next_cursor,
            prs_next_cursor: data.prs_next_cursor,
            loading_more: false,
            request_generation: 0,
            pending_jump: None,
            timeline: FxHashMap::default(),
            ci_requested: FxHashMap::default(),
            // 帶快取資料重開時沒有任何選取變動或 update_data 會觸發請求，
            // 由第一個 Tick 補送初始選取項目的 timeline。
            timeline_due: Some(Instant::now()),
            last_preview_len: 0,
            body_rev: 0,
            preview_cache: PreviewCache::default(),
            preview_height: 0,
            click_hits: Vec::new(),
            scroll_area: Rect::default(),
            scroll_rows: 0,
            expand_commits: false,
            label_mode: LabelMode::default(),
            diff_stat_thresholds: DiffStatThresholds::default(),
            tx,
        }
    }

    pub fn marquee_id(&self) -> Option<std::sync::Arc<str>> {
        let tab = match self.active_tab {
            GitHubTab::Issues => "issues",
            GitHubTab::PullRequests => "prs",
            // 卡片標題在邊框上，不跑馬燈
            GitHubTab::Branches | GitHubTab::Ci => return None,
        };
        let idx = self.actual_index(self.selected_index);
        let num = match self.active_tab {
            GitHubTab::Issues => self.issues.get(idx).map(|i| i.number)?,
            GitHubTab::PullRequests => self.pull_requests.get(idx).map(|p| p.number)?,
            GitHubTab::Branches | GitHubTab::Ci => return None,
        };
        Some(std::sync::Arc::from(format!("gh:{tab}:{num}")))
    }

    pub fn marquee_needed(&self) -> bool {
        self.selected_row_overflows.get()
    }

    pub fn take_before_view(&mut self) -> View<'a> {
        std::mem::take(&mut self.before)
    }

    pub(super) fn before_view_mut(&mut self) -> &mut View<'a> {
        &mut self.before
    }

    /// 交出目前持有的資料快照，供 `App` 在關閉 view 時暫存。比照
    /// [`Self::take_before_view`]：view 即將被丟棄，直接 take 沒有殘留成本。
    pub fn take_data(&mut self) -> GitHubData {
        GitHubData {
            issues: std::mem::take(&mut self.issues),
            pull_requests: std::mem::take(&mut self.pull_requests),
            state_filter: self.state_filter,
            issues_next_cursor: self.issues_next_cursor.take(),
            prs_next_cursor: self.prs_next_cursor.take(),
        }
    }

    pub fn state_filter(&self) -> StateFilter {
        self.state_filter
    }

    pub fn label_mode(&self) -> LabelMode {
        self.label_mode
    }

    /// 只給 `View::of_github` 在建構時設定初始值（從 `App::github_label_mode`
    /// 帶入 session 記住的選擇）——消費 `self` 讓「只能在建構時用一次」
    /// 直接寫進型別，不用靠註解自律；其餘地方一律用 `toggle_label_mode`。
    pub(crate) fn with_label_mode(mut self, mode: LabelMode) -> Self {
        self.label_mode = mode;
        self
    }

    pub(crate) fn with_diff_stat_thresholds(mut self, thresholds: DiffStatThresholds) -> Self {
        self.diff_stat_thresholds = thresholds;
        self
    }

    pub(crate) fn with_ci_interval(mut self, interval: Duration) -> Self {
        self.ci_interval = interval;
        self
    }

    pub fn next_cursor(&self, kind: GhItemKind) -> Option<String> {
        match kind {
            GhItemKind::Issue => self.issues_next_cursor.clone(),
            GhItemKind::PullRequest => self.prs_next_cursor.clone(),
        }
    }

    pub fn set_flash(&mut self, msg: String, is_error: bool) {
        self.flash_message = Some((msg, is_error));
    }

    /// 列表有內容時置中錯誤訊息不會畫出來（見 render.rs），改用 flash 告知
    /// 這次重抓失敗、畫面上是舊資料。
    pub fn set_error(&mut self, msg: String) {
        if !matches!(self.load_state, LoadState::Loading) {
            return;
        }
        if self.current_list_len() == 0 {
            self.load_state = LoadState::Error(msg);
        } else {
            self.load_state = LoadState::Idle;
            self.set_flash(msg, true);
        }
    }

    /// 資料跟目前持有的一模一樣時只收尾 Loading 指示器，不重置捲動位置、
    /// 選取列或 timeline 快取——背景自動 refresh 拿到同樣的資料時，
    /// 不該把使用者正在看的位置甩掉。游標仍然要換新：這批資料雖然跟畫面上
    /// 的一樣，但可能是從一個游標已經往前推進的請求抓回來的，沿用舊游標
    /// 會讓「載入更多」拿過期游標重複抓同一頁。選取項目的 timeline（含
    /// commit CI 狀態）會就地重新請求，新內容落地前畫面不變——見
    /// `refresh_selected_timeline`。
    pub fn update_data(
        &mut self,
        issues: Vec<GhIssue>,
        pull_requests: Vec<GhPullRequest>,
        issues_next_cursor: Option<String>,
        prs_next_cursor: Option<String>,
    ) {
        // CI 顏色變了不算清單變了，先寫進舊清單，才不會因此重置捲動與 timeline 快取
        for new in &pull_requests {
            self.set_pr_ci(new.number, new.ci);
        }
        if self.issues == issues && self.pull_requests == pull_requests {
            self.issues_next_cursor = issues_next_cursor;
            self.prs_next_cursor = prs_next_cursor;
            self.refresh_selected_timeline();
            self.finish_loading();
            return;
        }
        self.load_state = LoadState::Idle;
        self.issues = issues;
        self.pull_requests = pull_requests;
        self.issues_next_cursor = issues_next_cursor;
        self.prs_next_cursor = prs_next_cursor;
        self.timeline.clear();
        self.ci_requested.clear();
        self.body_rev = self.body_rev.wrapping_add(1);
        self.bump_generation();
        // 搜尋字串與作者篩選都還在，索引要跟著新清單重算（也會修正選取索引避免越界）
        self.refresh_filter_after_data_change();
        self.preview_offset = 0;
        self.request_timeline_for_selected();
    }

    /// 結果直接取代整份清單（Branches 沒有分頁／增量更新）；選取位置超出範圍時夾回。
    pub fn set_branches(&mut self, result: Result<(Vec<GhBranch>, bool), String>) {
        match result {
            Ok((branches, truncated)) => {
                self.branches = branches;
                self.branches_truncated = truncated;
                self.branches_loaded = true;
                self.branches_load = LoadState::Idle;
                self.refresh_filter_after_data_change();
            }
            Err(e) if self.branches.is_empty() => self.branches_load = LoadState::Error(e),
            // 已有舊資料時保留畫面，只用 flash 告知這次重抓失敗
            Err(e) => {
                self.branches_load = LoadState::Idle;
                self.set_flash(e, true);
            }
        }
        if self.active_tab == GitHubTab::Branches {
            let max = self.current_list_len().saturating_sub(1);
            self.selected_index = self.selected_index.min(max);
            self.adjust_scroll();
        }
        if std::mem::take(&mut self.branches_reload_pending) {
            self.reload_branches();
        }
    }

    /// 開 view 時已預載；只有預載失敗（`branches_loaded` 仍為 false）才會在
    /// 切進 Branches 分頁時重試。
    fn ensure_branches_loaded(&mut self) {
        if self.active_tab == GitHubTab::Branches && !self.branches_loaded {
            self.reload_branches();
        }
    }

    fn reload_branches(&mut self) {
        if matches!(self.branches_load, LoadState::Loading) {
            return;
        }
        self.branches_load = LoadState::Loading;
        self.tx.send(AppEvent::LoadGitHubBranches);
    }

    /// fetch 完成後重載：載入途中的話排隊，等進行中那次回來再跑（見 `branches_reload_pending`）。
    pub(crate) fn reload_branches_after_fetch(&mut self) {
        if matches!(self.branches_load, LoadState::Loading) {
            self.branches_reload_pending = true;
        } else {
            self.reload_branches();
        }
    }

    /// 目前分頁的載入狀態；header 的「重新載入中」與空清單的提示都看這個。
    fn list_load_state(&self) -> &LoadState {
        match self.active_tab {
            GitHubTab::Branches => &self.branches_load,
            GitHubTab::Ci => &self.ci_load,
            GitHubTab::Issues | GitHubTab::PullRequests => &self.load_state,
        }
    }

    fn finish_loading(&mut self) {
        if matches!(self.load_state, LoadState::Loading) {
            self.load_state = LoadState::Idle;
        }
    }

    /// generation 不符（view 關閉重開、或又切換了 filter）就直接丟棄這頁——
    /// 分頁游標是靠 generation 驗證新舊的增量更新，跟 `update_data` 的整批
    /// 快照替換不是同一種東西，見 `App::on_github_data_loaded` 的註解。
    pub fn append_issues(
        &mut self,
        items: Vec<GhIssue>,
        next_cursor: Option<String>,
        generation: u64,
    ) {
        if generation != self.request_generation {
            return;
        }
        self.issues.extend(items);
        self.recompute_filtered_indices();
        self.issues_next_cursor = next_cursor;
        self.loading_more = false;
        if self.pending_jump.is_some() {
            self.try_resolve_jump();
        }
    }

    pub fn append_pull_requests(
        &mut self,
        items: Vec<GhPullRequest>,
        next_cursor: Option<String>,
        generation: u64,
    ) {
        if generation != self.request_generation {
            return;
        }
        self.pull_requests.extend(items);
        self.recompute_filtered_indices();
        self.prs_next_cursor = next_cursor;
        self.loading_more = false;
        if self.pending_jump.is_some() {
            self.try_resolve_jump();
        }
    }

    fn bump_generation(&mut self) {
        self.request_generation = self.request_generation.wrapping_add(1);
        self.loading_more = false;
        self.pending_jump = None;
    }

    fn try_resolve_jump(&mut self) {
        let Some(number) = self.pending_jump else {
            return;
        };

        let found = match self.active_tab {
            GitHubTab::Issues => self.issues.iter().position(|i| i.number == number),
            GitHubTab::PullRequests => self.pull_requests.iter().position(|p| p.number == number),
            // branch、CI 卡片沒有編號可跳（prompt Confirm 已擋）；從別的分頁帶過來的
            // pending_jump 在此丟棄
            GitHubTab::Branches | GitHubTab::Ci => {
                self.pending_jump = None;
                return;
            }
        };
        if let Some(idx) = found {
            // `idx` 是原始清單的位置，要等於可視索引就不能有作者篩選
            // （搜尋字串在呼叫端已清掉）。
            if let Some(slot) = self.author_slot_mut() {
                *slot = None;
            }
            self.recompute_filtered_indices();
            self.selected_index = idx;
            self.preview_offset = 0;
            self.adjust_scroll();
            self.pending_jump = None;
            self.request_timeline_for_selected();
            return;
        }

        if self.current_has_next_cursor() {
            if self.loading_more {
                return;
            }
            self.dispatch_load_more();
            return;
        }

        let filter = self.state_filter.label();
        let msg = match self.active_tab {
            GitHubTab::Issues => {
                t!(
                    "github.jump.not_found_issues",
                    number = number,
                    filter = filter
                )
            }
            GitHubTab::PullRequests | GitHubTab::Branches | GitHubTab::Ci => {
                t!(
                    "github.jump.not_found_prs",
                    number = number,
                    filter = filter
                )
            }
        };
        self.set_flash(msg.into_owned(), true);
        self.pending_jump = None;
    }

    /// 選取變動只排程，不立即送請求。
    fn schedule_timeline_for_selected(&mut self, now: Instant) {
        self.timeline_due = Some(now + TIMELINE_DEBOUNCE);
    }

    /// 由 App 的 Tick 呼叫，到期才真的送請求。`now` 由呼叫端傳入，
    /// 測試才不必依賴真實時鐘（比照 `KeyState::register_quit_press`）。
    pub fn on_tick(&mut self, now: Instant) {
        if self.timeline_due.is_some_and(|due| now >= due) {
            self.timeline_due = None;
            self.request_timeline_for_selected();
        }
        // 只在 CI 分頁停留時輪詢；切離分頁或關閉 view 條件自然不成立。全綠也照送：
        // 要發現新 push、新 PR 與關閉的 PR（沒有東西要抓時載入流程會跳過查 CI）。
        if self.active_tab == GitHubTab::Ci
            && !self.ci_in_flight
            && self.ci_due.is_some_and(|due| now >= due)
        {
            self.ci_due = None;
            self.ci_in_flight = true;
            if self.ci.is_empty() {
                self.ci_load = LoadState::Loading;
            }
            self.tx.send(AppEvent::LoadGitHubCi {
                generation: self.ci_generation,
            });
        }
    }

    /// 切進 CI 分頁時立刻排一次載入（`on_tick` 實際送出）。
    fn schedule_ci_now(&mut self, now: Instant) {
        if !self.ci_in_flight {
            self.ci_due = Some(now);
        }
    }

    /// 給 `App` 組載入請求用：目前的快取（`r` 之後是空的，整批重抓）與仍在重跑
    /// 觀察期內的 PR 編號。
    pub fn ci_snapshot(&mut self, now: Instant) -> (Vec<CiEntry>, Vec<u64>) {
        self.ci_observe.retain(|&(_, until)| until > now);
        let observing = self.ci_observe.iter().map(|&(n, _)| n).collect();
        let cache = if std::mem::take(&mut self.ci_refetch_all) {
            Vec::new()
        } else {
            self.ci.clone()
        };
        (cache, observing)
    }

    /// `generation` 不符（期間 `r` 或重跑讓結果過期）就丟掉，立刻重排；不論符不符都
    /// 清 in-flight——每個請求恰有一個回應，不清的話下一輪永遠送不出去。
    pub fn set_ci(&mut self, generation: u64, result: Result<Vec<CiEntry>, String>, now: Instant) {
        self.ci_in_flight = false;
        if generation != self.ci_generation {
            self.ci_due = Some(now);
            return;
        }
        self.ci_due = Some(now + self.ci_interval);
        match result {
            Ok(entries) => {
                self.ci_load = LoadState::Idle;
                // 抓到 Pending 代表重跑已生效，觀察期可以結束
                self.ci_observe.retain(|&(n, _)| {
                    !entries
                        .iter()
                        .any(|e| e.number == n && e.state() == CiState::Pending)
                });
                // 回應抵達時使用者可能已切到別的分頁，那時 `selected_index` 屬於別人，不能動
                let on_ci = self.active_tab == GitHubTab::Ci;
                let selected = if on_ci {
                    self.selected_ci().map(|e| e.number)
                } else {
                    None
                };
                self.ci = entries;
                // 資料載入不是使用者改篩選條件，不能動到捲動位置
                self.recompute_filtered_indices();
                if on_ci {
                    // 重排後用編號找回原本選中的 PR；找不到就夾範圍
                    if let Some(pos) = selected.and_then(|n| self.visible_ci_position(n)) {
                        self.selected_index = pos;
                    }
                    let max = self.current_list_len().saturating_sub(1);
                    self.selected_index = self.selected_index.min(max);
                    self.adjust_scroll();
                }
            }
            Err(e) if self.ci.is_empty() => self.ci_load = LoadState::Error(e),
            // 已有舊資料時保留畫面，只用 flash 告知這次重抓失敗
            Err(e) => {
                self.ci_load = LoadState::Idle;
                self.set_flash(e, true);
            }
        }
    }

    /// PR 編號在目前可見清單（含搜尋篩選）中的位置。
    fn visible_ci_position(&self, number: u64) -> Option<usize> {
        if self.has_active_filter() {
            self.filtered_ci_indices
                .iter()
                .position(|&i| self.ci[i].number == number)
        } else {
            self.ci.iter().position(|e| e.number == number)
        }
    }

    /// 重跑完成。`Ok(0)` 是沒東西可重跑，給提示而非成功；成功則讓進行中的舊回應
    /// 失效、立刻重抓，並進入觀察期。
    pub fn on_ci_rerun_done(&mut self, number: u64, result: Result<usize, String>, now: Instant) {
        match result {
            Ok(0) => self.set_flash(t!("github.flash.ci_nothing_to_rerun").into_owned(), true),
            Ok(count) => {
                self.set_flash(
                    t!(
                        "github.flash.ci_rerun_started",
                        number = number,
                        count = count
                    )
                    .into_owned(),
                    false,
                );
                self.ci_generation = self.ci_generation.wrapping_add(1);
                self.ci_due = Some(now);
                self.ci_observe.retain(|&(n, _)| n != number);
                self.ci_observe.push((number, now + CI_RERUN_OBSERVE));
            }
            Err(e) => self.set_flash(t!("github.flash.ci_rerun_failed", e = e).into_owned(), true),
        }
    }

    /// CI 分頁的 `r`：下一次載入不信任快取，整批重抓。
    fn refresh_ci(&mut self) {
        self.ci_refetch_all = true;
        self.ci_generation = self.ci_generation.wrapping_add(1);
        if self.ci.is_empty() {
            self.ci_load = LoadState::Loading;
        }
        // 進行中的請求會以舊 generation 回來被丟掉，那時才重排；沒有就現在排
        self.schedule_ci_now(Instant::now());
    }

    /// CI 分頁目前選中的卡片。
    pub(super) fn selected_ci(&self) -> Option<&CiEntry> {
        self.ci.get(self.actual_index(self.selected_index))
    }

    /// 選中卡片的重跑選項；兩個選項都沒有可重跑的 run 就只給提示。
    fn try_ci_rerun(&mut self) {
        let Some(entry) = self.selected_ci() else {
            return;
        };
        let failed_runs = entry.rerun_run_ids(RerunScope::FailedOnly);
        let all_runs = entry.rerun_run_ids(RerunScope::All);
        if failed_runs.is_empty() && all_runs.is_empty() {
            self.set_flash(t!("github.flash.ci_nothing_to_rerun").into_owned(), true);
            return;
        }
        self.tx.send(AppEvent::OpenCiRerunPrompt {
            number: entry.number,
            failed_runs,
            all_runs,
        });
    }

    /// 切進分頁時的收尾：Branches 預載失敗時重試；CI 立刻排一次載入。
    fn on_enter_tab(&mut self) {
        self.ensure_branches_loaded();
        if self.active_tab == GitHubTab::Ci {
            self.schedule_ci_now(Instant::now());
        }
    }

    /// 更新同編號的所有列；顏色有變時，已快取的詳情視為過時
    /// （首頁回應自己的 entry 隨後會在 `append_timeline_items` 清掉標記）。
    fn set_pr_ci(&mut self, number: u64, ci: Option<CheckState>) {
        let mut changed = false;
        for pr in self.pull_requests.iter_mut().filter(|p| p.number == number) {
            changed |= pr.ci != ci;
            pr.ci = ci;
        }
        if changed {
            if let Some(entry) = self.timeline.get_mut(&(GhItemKind::PullRequest, number)) {
                entry.ci_stale = true;
            }
        }
    }

    fn request_timeline_for_selected(&mut self) {
        // 排程的請求對象永遠是到期當下的選取項目，立即送出就等於把它做完了
        self.timeline_due = None;
        let Some((number, kind)) = self.selected_number_and_kind() else {
            return;
        };
        let pending = self.is_ci_pending(number, kind);
        let entry = self.timeline.entry((kind, number)).or_default();
        match entry.state {
            TimelineLoad::NotRequested => {
                entry.state = TimelineLoad::Loading;
                self.send_timeline_first_page(number, kind);
            }
            // CI 還在跑的 PR 切回來時重抓，黃色才會變
            TimelineLoad::Loaded if pending || entry.ci_stale => {
                self.refresh_selected_timeline();
            }
            TimelineLoad::Loading | TimelineLoad::Loaded | TimelineLoad::Error(_) => {}
        }
    }

    fn send_timeline_first_page(&mut self, number: u64, kind: GhItemKind) {
        let ci_rows = match kind {
            GhItemKind::Issue => Vec::new(),
            GhItemKind::PullRequest => self.ci_rows_to_refresh(),
        };
        for &row in &ci_rows {
            self.ci_requested.insert(row, number);
        }
        self.tx.send(AppEvent::LoadGitHubTimeline {
            number,
            kind,
            after: None,
            ci_rows,
        });
    }

    fn is_ci_pending(&self, number: u64, kind: GhItemKind) -> bool {
        kind == GhItemKind::PullRequest
            && self
                .pull_requests
                .iter()
                .any(|p| p.number == number && is_open_pending(p))
    }

    /// 抓 PR timeline 時順便更新顏色的編號：選取的 PR 加上已載入的黃色列，
    /// 離游標近的優先，被篩選隱藏的排最後，最多 [`CI_BATCH_SIZE`] 個。
    fn ci_rows_to_refresh(&self) -> Vec<u64> {
        let mut visible: Vec<usize> = (0..self.current_list_len()).collect();
        visible.sort_by_key(|&v| v.abs_diff(self.selected_index));
        let selected = self.actual_index(self.selected_index);
        let visible = visible.into_iter().map(|v| self.actual_index(v));
        let mut seen = FxHashSet::default();
        // 隱藏列靠「整份清單接在後面 + `seen` 去重」取得，不必另外算差集
        visible
            .chain(0..self.pull_requests.len())
            .filter_map(|i| {
                let pr = self.pull_requests.get(i)?;
                (i == selected || is_open_pending(pr)).then_some(pr.number)
            })
            .filter(|&n| seen.insert(n))
            .take(CI_BATCH_SIZE)
            .collect()
    }

    /// 只重抓目前選取項目的 timeline（含 commit CI 狀態），供 `update_data`
    /// 在清單沒變時、以及切回 CI 還在跑的 PR 時呼叫。`state` 全程停在 `Loaded`（除非還沒載入過），
    /// `items` 保持原樣直到新資料落地才在 `append_timeline_items` 原地
    /// 替換——沒有 remove/clear，不會有中繼的空畫面，捲動位置也不受影響。
    fn refresh_selected_timeline(&mut self) {
        let Some((number, kind)) = self.selected_number_and_kind() else {
            return;
        };
        let entry = self.timeline.entry((kind, number)).or_default();
        // 已經有載入更多／上一次刷新在飛就不重複發
        if entry.loading_more || entry.refreshing {
            return;
        }
        // 窮舉寫法（比照 preview.rs 的 cache_key）：新增的 TimelineLoad
        // 變體不能悄悄落進某個分支，逼著這裡明確決定它該怎麼處理。
        match entry.state {
            // 已經有首次載入在飛，不重複發
            TimelineLoad::Loading => return,
            // 還沒載入過：畫面本來就沒東西，照首次載入的樣子顯示 loading 提示
            TimelineLoad::NotRequested => entry.state = TimelineLoad::Loading,
            // 已有內容（Loaded 或 Error）：畫面留著舊內容，state 刻意不動
            TimelineLoad::Loaded | TimelineLoad::Error(_) => entry.refreshing = true,
        }
        self.send_timeline_first_page(number, kind);
    }

    fn maybe_load_more_timeline(&mut self) {
        let visible = self.preview_height;
        let near_bottom = self
            .preview_offset
            .saturating_add(visible)
            .saturating_add(TIMELINE_LOAD_MORE_THRESHOLD)
            >= self.last_preview_len;
        if !near_bottom {
            return;
        }
        let Some((number, kind)) = self.selected_number_and_kind() else {
            return;
        };
        let Some(entry) = self.timeline.get_mut(&(kind, number)) else {
            return;
        };
        if entry.state != TimelineLoad::Loaded
            || entry.loading_more
            || entry.refreshing
            || entry.next_cursor.is_none()
        {
            return;
        }
        let cursor = entry.next_cursor.clone();
        entry.loading_more = true;
        self.tx.send(AppEvent::LoadGitHubTimeline {
            number,
            kind,
            after: cursor,
            ci_rows: Vec::new(),
        });
    }

    /// `after` 由回應自己帶回請求時的值，用來判斷這是不是第一頁——不是靠
    /// `entry.loading_more` 猜，避免刷新請求跟「載入更多」請求交錯時，
    /// 先落地的那個被誤判成另一種而清錯或漏清內容。
    pub fn append_timeline_items(
        &mut self,
        number: u64,
        kind: GhItemKind,
        after: Option<String>,
        page: GhTimelinePage,
    ) {
        // CI／review／commit block 畫在 Body 之前、緊接 header（見
        // `timeline::leading`），它們的行數一變（首次載入長出來、載入更多插進新
        // commit、刷新時 CI 狀態或 review 摘要改變），Body 以下的內容就整段位移。
        // 各 block 的高度可能變多也可能變少（force-push 後新 head 還沒有
        // check），所以分開量、分段對映（見 `timeline::remap`）：頂端在前一個
        // 區塊內、後一個區塊長高時，後一個的內容也被推下去，同樣要補。首次載入也要補：使用者可能
        // 在 timeline 回來前就已經往下讀 Body，這時 `leading_heights` 全零，
        // 整段平移新增的高度。頂端在 header 內時上面的內容沒動，不補。超出
        // 底端的情況交給 `render_preview` 的 clamp。冷快取（還沒 render 過）
        // 沒有起點可比，使用者也不可能已經捲動，直接略過。
        let leading_start = if self.selected_number_and_kind() == Some((number, kind)) {
            self.preview_cache.leading_start(self.active_tab, number)
        } else {
            None
        };

        // 只寫顏色：draft、狀態等欄位若用晚到的回應覆蓋，會蓋掉剛切換的結果
        for &(row, ci) in &page.ci_rows {
            if self.ci_requested.get(&row) == Some(&number) {
                self.set_pr_ci(row, ci);
            }
        }

        let entry = self.timeline.entry((kind, number)).or_default();
        let before = leading_start
            .map(|start| (start, timeline::leading_heights(entry, self.expand_commits)));
        // CI 只有首頁會查（見 `github::build_timeline_query`），載入更多的頁面
        // 帶的是空清單，不能拿來覆寫。
        if after.is_none() {
            entry.items.clear();
            entry.ci_stale = false;
            entry.ci_checks = page.ci_checks;
            entry.review_summary = page.review_summary;
        }
        entry.items.extend(page.items);
        entry.next_cursor = page.next_cursor;
        entry.mergeable = page.mergeable;
        entry.state = TimelineLoad::Loaded;
        entry.loading_more = false;
        entry.refreshing = false;
        entry.rev = entry.rev.wrapping_add(1);

        if let Some((start, before)) = before {
            if let Some(rel) = self.preview_offset.checked_sub(start) {
                let now = timeline::leading_heights(entry, self.expand_commits);
                self.preview_offset = start + timeline::remap(before, now, rel);
            }
        }
    }

    pub fn set_timeline_error(&mut self, number: u64, kind: GhItemKind, error: String) {
        let entry = self.timeline.entry((kind, number)).or_default();
        // 已經有內容（背景刷新或載入更多失敗）就不要把畫面換成錯誤提示——
        // `build_timeline` 的 Error 分支不看 `items`，整條 timeline 會被
        // 蓋掉，剛好推翻 `refreshing` 存在的理由（重抓中畫面不能塌）。只有
        // 首次載入失敗（`state` 還不是 `Loaded`）才沒有內容可保留，需要
        // 整頁報錯。
        if entry.state != TimelineLoad::Loaded {
            entry.state = TimelineLoad::Error(error);
        }
        // 兩個旗標都要清：漏了 refreshing，這個項目從此按 r 永遠被
        // refresh_selected_timeline 的 guard 擋掉；漏了 loading_more，
        // maybe_load_more_timeline 會誤判成一直有請求在飛，永遠不再觸發
        // 真正的載入更多。
        entry.refreshing = false;
        entry.loading_more = false;
    }

    fn current_has_next_cursor(&self) -> bool {
        match self.active_tab {
            GitHubTab::Issues => self.issues_next_cursor.is_some(),
            GitHubTab::PullRequests => self.prs_next_cursor.is_some(),
            GitHubTab::Branches | GitHubTab::Ci => false,
        }
    }

    fn dispatch_load_more(&mut self) {
        let Some(kind) = self.active_tab.kind() else {
            return;
        };
        self.loading_more = true;
        self.tx.send(AppEvent::LoadMoreGitHub {
            kind,
            generation: self.request_generation,
        });
    }

    pub fn update_body_for_item(&mut self, number: u64, kind: GhItemKind, new_body: String) {
        match kind {
            GhItemKind::Issue => {
                if let Some(issue) = self.issues.iter_mut().find(|i| i.number == number) {
                    issue.body = new_body;
                }
            }
            GhItemKind::PullRequest => {
                if let Some(pr) = self.pull_requests.iter_mut().find(|p| p.number == number) {
                    pr.body = new_body;
                }
            }
        }
        self.body_rev = self.body_rev.wrapping_add(1);
        self.preview_offset = 0;
    }

    /// 窄版提示列放不下多少組，`?` 開說明就排第一，剩下的看得到幾組算幾組
    /// （見 `widget::fit_key_groups`）。文字輸入中 `?` 是字元，不提示。
    pub fn status_hints(&self) -> Vec<HintSpec> {
        let mut hints = self.base_status_hints();
        if self.is_narrow() && !self.is_prompt_focused() {
            hints.insert(0, h(&[UserEvent::HelpToggle], t!("common.hint.help")));
        }
        hints
    }

    fn base_status_hints(&self) -> Vec<HintSpec> {
        match self.focus {
            GitHubFocus::CheckboxEdit => {
                vec![
                    h(&[UserEvent::NavigateLeft], t!("common.hint.toggle")),
                    h(&[UserEvent::Confirm], t!("common.hint.submit")),
                    h(&[UserEvent::Cancel], t!("common.hint.cancel")),
                ]
            }
            GitHubFocus::Prompt => {
                vec![
                    h(&[UserEvent::Confirm], t!("common.hint.done")),
                    h(&[UserEvent::Cancel], t!("common.hint.clear_close")),
                ]
            }
            GitHubFocus::Preview => {
                let mut hints = vec![h(&[UserEvent::Cancel], t!("common.hint.back"))];
                hints.extend(self.action_hints());
                hints.extend(self.commit_log_hint());
                if self.selected_has_related() {
                    hints.push(h(&[UserEvent::DetailPaneToggle], t!("common.hint.related")));
                }
                hints.push(h(&[UserEvent::Refresh], t!("common.hint.refresh")));
                hints
            }
            GitHubFocus::List => {
                if self.current_list_len() == 0 {
                    return match self.list_load_state() {
                        LoadState::Loading => {
                            vec![h(&[UserEvent::Cancel], t!("common.hint.close"))]
                        }
                        LoadState::Error(_) => {
                            vec![
                                h(&[UserEvent::Refresh], t!("common.hint.retry")),
                                h(&[UserEvent::Cancel], t!("common.hint.close")),
                            ]
                        }
                        LoadState::Idle => vec![
                            h(&[UserEvent::Refresh], t!("common.hint.refresh")),
                            h(&[UserEvent::Cancel], t!("common.hint.close")),
                        ],
                    };
                }
                if self.active_tab == GitHubTab::Branches {
                    return vec![
                        h(
                            &[UserEvent::RefList, UserEvent::RefListPrev],
                            t!("common.hint.switch_tab"),
                        ),
                        h(&[UserEvent::Search], t!("common.hint.search")),
                        h(&[UserEvent::Refresh], t!("common.hint.refresh")),
                        h(&[UserEvent::AuthorFilter], t!("common.hint.author_filter")),
                        h(&[UserEvent::ShortCopy], t!("common.hint.copy_url")),
                        h(&[UserEvent::FullCopy], t!("common.hint.create_pr")),
                        h(&[UserEvent::TagCopy], t!("common.hint.branch_name")),
                        h(&[UserEvent::GitHubToggle], t!("common.hint.close")),
                    ];
                }
                if self.active_tab == GitHubTab::Ci {
                    return vec![
                        h(&[UserEvent::RefList], t!("common.hint.switch_tab")),
                        h(&[UserEvent::CiRerun], t!("common.hint.ci_rerun")),
                        h(&[UserEvent::Confirm], t!("common.hint.open_checks")),
                        h(&[UserEvent::Search], t!("common.hint.search")),
                        h(&[UserEvent::Refresh], t!("common.hint.refresh")),
                        h(&[UserEvent::ShortCopy], t!("common.hint.copy_url")),
                        h(&[UserEvent::GitHubToggle], t!("common.hint.close")),
                    ];
                }
                // contextual action 隨選取項目變動、使用者猜不到，排在靜態提示之前，
                // 讓被終端寬度切掉的是 help 裡查得到的那些。
                let mut hints = vec![h(
                    &[UserEvent::RefList, UserEvent::RefListPrev],
                    t!("common.hint.switch_tab"),
                )];
                hints.extend(self.action_hints());
                hints.extend([
                    h(&[UserEvent::Search], t!("common.hint.search")),
                    h(&[UserEvent::Confirm], t!("common.hint.preview")),
                    h(&[UserEvent::Refresh], t!("common.hint.refresh")),
                    h(&[UserEvent::Filter], t!("common.hint.filter")),
                    h(&[UserEvent::AuthorFilter], t!("common.hint.author_filter")),
                    h(&[UserEvent::ShortCopy], t!("common.hint.copy_url")),
                    h(&[UserEvent::FullCopy], t!("common.hint.open")),
                    h(&[UserEvent::TagCopy], t!("common.hint.num")),
                ]);
                hints.extend(self.commit_log_hint());
                hints.extend(self.label_mode_hint());
                if self.selected_has_related() {
                    hints.push(h(&[UserEvent::DetailPaneToggle], t!("common.hint.related")));
                }
                hints.push(h(&[UserEvent::GitHubToggle], t!("common.hint.close")));
                hints
            }
        }
    }

    /// 這個 view 有可能顯示的每一條狀態列提示，給
    /// `help::status_hints_are_bound_and_documented` 拿去跟說明頁比對。
    ///
    /// 樣本資料與掃描都放在這裡而不是 help 裡：`focus`／`active_tab` 這些欄位
    /// 對別的模組是私有的，而「哪些狀態組合會長出不同提示」也只有這個模組知道。
    #[cfg(test)]
    pub(crate) fn every_status_hint() -> Vec<HintSpec> {
        use crate::github::{DiffStat, GhAuthor, GhRelatedIssue};

        let author = || GhAuthor {
            login: "alice".to_string(),
        };
        let related = || {
            vec![GhRelatedIssue {
                number: 9,
                title: "related".to_string(),
                state: "OPEN".to_string(),
                url: String::new(),
            }]
        };
        let issue = |number, state: &str, sub_issues: Vec<GhRelatedIssue>| GhIssue {
            number,
            title: "t".to_string(),
            state: state.to_string(),
            labels: Vec::new(),
            author: author(),
            created_at: String::new(),
            body: String::new(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            parent: None,
            sub_issues,
        };
        let pr = |number, state: &str, is_draft, linked_issues| GhPullRequest {
            number,
            title: "t".to_string(),
            state: state.to_string(),
            labels: Vec::new(),
            author: author(),
            head_ref_name: "topic".to_string(),
            head_owner: None,
            head_ref_oid: "deadbeef".to_string(),
            base_ref_name: "main".to_string(),
            is_draft,
            head_branch_deletable: true,
            body: String::new(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            linked_issues,
            diff_stat: DiffStat::default(),
            ci: None,
        };

        let data = GitHubData {
            issues: vec![issue(1, "OPEN", related()), issue(2, "CLOSED", Vec::new())],
            pull_requests: vec![
                pr(3, "OPEN", false, related()),
                pr(4, "OPEN", true, Vec::new()),
                pr(5, "MERGED", false, Vec::new()),
            ],
            ..Default::default()
        };
        let (tx, _rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, data, tx);
        view.branches = vec![GhBranch {
            name: "topic".to_string(),
            head_oid: "deadbeef".to_string(),
            committer_date: "2026-01-01".to_string(),
            author: "alice".to_string(),
            diff_stat: None,
            url: String::new(),
        }];
        view.ci = vec![CiEntry {
            number: 3,
            title: "t".to_string(),
            url: String::new(),
            branch: "topic".to_string(),
            head_sha: "deadbeef".to_string(),
            checks: Vec::new(),
        }];

        let mut all = Vec::new();
        for focus in [
            GitHubFocus::List,
            GitHubFocus::Preview,
            GitHubFocus::Prompt,
            GitHubFocus::CheckboxEdit,
        ] {
            for tab in [
                GitHubTab::Issues,
                GitHubTab::PullRequests,
                GitHubTab::Branches,
                GitHubTab::Ci,
            ] {
                for expand in [false, true] {
                    for label_mode in [LabelMode::Names, LabelMode::Swatches] {
                        view.focus = focus;
                        view.active_tab = tab;
                        view.expand_commits = expand;
                        view.label_mode = label_mode;
                        for i in 0..view.current_list_len() {
                            view.selected_index = i;
                            all.extend(view.status_hints());
                        }
                    }
                }
            }
        }

        // 空清單的三條分支走的是另一組提示，清單有東西時掃不到。
        view.issues.clear();
        view.pull_requests.clear();
        view.branches.clear();
        view.ci.clear();
        view.focus = GitHubFocus::List;
        for tab in [GitHubTab::Issues, GitHubTab::Branches, GitHubTab::Ci] {
            view.active_tab = tab;
            for make_state in [
                || LoadState::Idle,
                || LoadState::Loading,
                || LoadState::Error(String::new()),
            ] {
                view.load_state = make_state();
                view.branches_load = make_state();
                view.ci_load = make_state();
                all.extend(view.status_hints());
            }
        }

        all
    }

    /// 同時收合／展開 commit 與 CI 區塊。
    ///
    /// CI／commit 區塊在 Body 之前，切換會把 Body 以下整段推動；頂端在
    /// header 內時不動，其餘（在 leading 區或 Body 以下）一律捲回 leading
    /// 起點，讓使用者直接看到切換的結果，而不是按了鍵卻畫面沒變。冷快取
    /// 沒有起點，維持原位；`render_preview` 的 clamp 會擋住捲過新結尾的情況。
    fn toggle_commit_log(&mut self) {
        self.expand_commits = !self.expand_commits;
        if let Some((number, _)) = self.selected_number_and_kind() {
            if let Some(start) = self.preview_cache.leading_start(self.active_tab, number) {
                self.preview_offset = self.preview_offset.min(start);
            }
        }
    }

    fn toggle_label_mode(&mut self) {
        self.label_mode = match self.label_mode {
            LabelMode::Names => LabelMode::Swatches,
            LabelMode::Swatches => LabelMode::Names,
        };
    }

    /// 就地更新 draft 狀態。`RefreshGitHub` 是非同步的，操作成功到列表刷新之間
    /// 若讀到過期的 `is_draft`，反向操作會挑錯方向，而 `gh pr ready` 對非 draft
    /// PR 是 idempotent 成功 — 使用者不會收到任何錯誤提示。
    pub fn set_pr_draft_flag(&mut self, number: u64, is_draft: bool) {
        if let Some(pr) = self.pull_requests.iter_mut().find(|p| p.number == number) {
            pr.is_draft = is_draft;
        }
    }

    /// 選取項目的 (編號, 型別, 狀態)，兩個分頁共用。
    fn selected_state_target(&self) -> Option<(u64, GhItemKind, &str)> {
        let idx = self.actual_index(self.selected_index);
        match self.active_tab {
            GitHubTab::Issues => self
                .issues
                .get(idx)
                .map(|i| (i.number, GhItemKind::Issue, i.state.as_str())),
            GitHubTab::PullRequests => self
                .pull_requests
                .get(idx)
                .map(|p| (p.number, GhItemKind::PullRequest, p.state.as_str())),
            GitHubTab::Branches | GitHubTab::Ci => None,
        }
    }

    fn action_hints(&self) -> Vec<HintSpec> {
        let Some((_, kind, state)) = self.selected_state_target() else {
            return Vec::new();
        };
        let mut hints = Vec::new();

        // merge 與 draft 切換只對 open 的 PR 有意義
        if matches!(self.active_tab, GitHubTab::PullRequests) && state == "OPEN" {
            let idx = self.actual_index(self.selected_index);
            if let Some(pr) = self.pull_requests.get(idx) {
                if !pr.is_draft {
                    hints.push(h(&[UserEvent::MergePr], t!("common.hint.merge_pr")));
                }
                hints.push(h(
                    &[UserEvent::TogglePrDraft],
                    PrDraftAction::for_pr(pr.is_draft).hint_label(),
                ));
            }
        }
        if let Some(action) = StateAction::for_state(state) {
            hints.push(h(&[UserEvent::ToggleIssueState], action.hint_label(kind)));
        }
        hints
    }

    /// 跟 `action_hints` 不同，不受 `state == "OPEN"` 限制——已關閉或已
    /// merge 的 PR 一樣有值得收合的 commit log。
    fn commit_log_hint(&self) -> Option<HintSpec> {
        if !matches!(self.active_tab, GitHubTab::PullRequests) {
            return None;
        }
        let label = if self.expand_commits {
            t!("github.hint.collapse_commits")
        } else {
            t!("github.hint.expand_commits")
        };
        Some(h(&[UserEvent::ToggleCommitLog], label))
    }

    /// 只在色塊模式下顯示：狀態與 label 只剩顏色，使用者要知道 `t` 可以看文字。
    fn label_mode_hint(&self) -> Option<HintSpec> {
        (self.label_mode == LabelMode::Swatches).then(|| {
            h(
                &[UserEvent::ToggleLabelMode],
                t!("common.hint.show_label_names"),
            )
        })
    }

    pub fn jump_to_issue(&mut self, number: u64) -> bool {
        let Some(raw_idx) = self.issues.iter().position(|i| i.number == number) else {
            return false;
        };
        self.active_tab = GitHubTab::Issues;
        self.focus = GitHubFocus::List;
        // 原始位置要等於可視索引，搜尋與作者篩選都得清掉
        self.issues_author = None;
        self.clear_search();
        self.selected_index = raw_idx;
        self.offset = 0;
        self.preview_offset = 0;
        self.adjust_scroll();
        self.request_timeline_for_selected();
        true
    }

    fn selected_has_related(&self) -> bool {
        let idx = self.actual_index(self.selected_index);
        match self.active_tab {
            GitHubTab::Issues => self
                .issues
                .get(idx)
                .is_some_and(|i| i.parent.is_some() || !i.sub_issues.is_empty()),
            GitHubTab::PullRequests => self
                .pull_requests
                .get(idx)
                .is_some_and(|p| !p.linked_issues.is_empty()),
            GitHubTab::Branches | GitHubTab::Ci => false,
        }
    }

    /// Shell 的 `{{number}}` 代入值：選取中的 issue／PR 編號。
    pub fn selected_number(&self) -> Option<u64> {
        // `actual_index` 在篩選零筆時回 0，不擋掉會拿到畫面上沒有的項目。
        if self.selected_index >= self.current_list_len() {
            return None;
        }
        match self.active_tab {
            GitHubTab::Ci => self.selected_ci().map(|e| e.number),
            _ => self.selected_number_and_kind().map(|(number, _)| number),
        }
    }

    fn selected_number_and_kind(&self) -> Option<(u64, GhItemKind)> {
        let idx = self.actual_index(self.selected_index);
        match self.active_tab {
            GitHubTab::Issues => self.issues.get(idx).map(|i| (i.number, GhItemKind::Issue)),
            GitHubTab::PullRequests => self
                .pull_requests
                .get(idx)
                .map(|p| (p.number, GhItemKind::PullRequest)),
            GitHubTab::Branches | GitHubTab::Ci => None,
        }
    }

    fn current_list_len(&self) -> usize {
        if self.has_active_filter() {
            self.current_filtered_indices().len()
        } else {
            match self.active_tab {
                GitHubTab::Issues => self.issues.len(),
                GitHubTab::PullRequests => self.pull_requests.len(),
                GitHubTab::Branches => self.branches.len(),
                GitHubTab::Ci => self.ci.len(),
            }
        }
    }

    fn current_filtered_indices(&self) -> &[usize] {
        match self.active_tab {
            GitHubTab::Issues => &self.filtered_issue_indices,
            GitHubTab::PullRequests => &self.filtered_pr_indices,
            GitHubTab::Branches => &self.filtered_branch_indices,
            GitHubTab::Ci => &self.filtered_ci_indices,
        }
    }

    fn has_active_filter(&self) -> bool {
        !self.search_input.value().is_empty() || self.current_author().is_some()
    }

    /// 目前分頁的作者篩選；CI 沒有作者篩選。
    fn current_author(&self) -> Option<&str> {
        match self.active_tab {
            GitHubTab::Issues => self.issues_author.as_deref(),
            GitHubTab::PullRequests => self.prs_author.as_deref(),
            GitHubTab::Branches => self.branches_author.as_deref(),
            GitHubTab::Ci => None,
        }
    }

    fn author_slot_mut(&mut self) -> Option<&mut Option<String>> {
        match self.active_tab {
            GitHubTab::Issues => Some(&mut self.issues_author),
            GitHubTab::PullRequests => Some(&mut self.prs_author),
            GitHubTab::Branches => Some(&mut self.branches_author),
            GitHubTab::Ci => None,
        }
    }

    /// 重載後篩選的作者已不在清單裡就回到所有作者，否則會卡在一個空清單。
    fn drop_vanished_authors(&mut self) {
        self.issues_author
            .take_if(|a| !self.issues.iter().any(|i| i.author.login == *a));
        self.prs_author
            .take_if(|a| !self.pull_requests.iter().any(|p| p.author.login == *a));
        self.branches_author
            .take_if(|a| !self.branches.iter().any(|b| b.author == *a));
    }

    /// 卡片一列放幾張，隨寬度變化，不浪費橫向空間。
    fn branch_columns(&self) -> usize {
        branches::columns(self.width)
    }

    /// 上下移動一次跨幾個項目：Branches、CI 是多欄卡片，一次跨一整列。
    fn nav_step(&self) -> usize {
        if self.active_tab.is_card_tab() {
            self.branch_columns()
        } else {
            1
        }
    }

    /// 卡片分頁可見的卡片列數。Branches 尾端有「僅顯示最近 N 個」時扣掉那一列，
    /// 要跟 `render_branches` 的版面一致。
    fn branch_visible_rows(&self) -> usize {
        let content = self.height.saturating_sub(3);
        let footer = self.active_tab == GitHubTab::Branches
            && self.branches_truncated
            && content > branches::CARD_HEIGHT as usize;
        (content - usize::from(footer)) / branches::CARD_HEIGHT as usize
    }

    /// `"`（Branches 也可用 `'`）：依作者篩選目前分頁，所有作者 → 各作者（依清單
    /// 出現順序）→ 回到所有作者。
    pub(super) fn cycle_author(&mut self) {
        let next = match self.active_tab {
            GitHubTab::Issues => next_author(
                self.issues.iter().map(|i| i.author.login.as_str()),
                self.issues_author.as_deref(),
            ),
            GitHubTab::PullRequests => next_author(
                self.pull_requests.iter().map(|p| p.author.login.as_str()),
                self.prs_author.as_deref(),
            ),
            GitHubTab::Branches => next_author(
                self.branches.iter().map(|b| b.author.as_str()),
                self.branches_author.as_deref(),
            ),
            GitHubTab::Ci => return,
        };
        if let Some(slot) = self.author_slot_mut() {
            *slot = next;
        }
        self.selected_index = 0;
        self.rebuild_filtered_indices();
        if !self.active_tab.is_card_tab() {
            self.schedule_timeline_for_selected(Instant::now());
        }
    }

    /// 載入完成後的收尾：作者消失就清掉篩選，重算索引，選取位置夾回範圍並確保可見。
    /// 不重設捲動位置（那是使用者改篩選條件時的事，見 `rebuild_filtered_indices`）。
    fn refresh_filter_after_data_change(&mut self) {
        self.drop_vanished_authors();
        self.recompute_filtered_indices();
        self.selected_index = self
            .selected_index
            .min(self.current_list_len().saturating_sub(1));
        self.adjust_scroll();
    }

    /// 把可視索引對應到實際資料索引（若有篩選則透過篩選對應）
    fn actual_index(&self, visible_idx: usize) -> usize {
        if self.has_active_filter() {
            self.current_filtered_indices()
                .get(visible_idx)
                .copied()
                .unwrap_or(0)
        } else {
            visible_idx
        }
    }

    /// 列表一屏能容納幾個項目（扣掉頂部 tab／prompt 的 3 列）；Branches 是
    /// 固定高度的卡片，一屏的項目數要除以卡片高度。
    fn list_rows(&self) -> usize {
        let rows = self.height.saturating_sub(3);
        match self.active_tab {
            GitHubTab::Branches | GitHubTab::Ci => {
                self.branch_visible_rows() * self.branch_columns()
            }
            GitHubTab::Issues | GitHubTab::PullRequests => rows,
        }
    }

    fn adjust_scroll(&mut self) {
        if self.height == 0 {
            return;
        }
        if self.active_tab.is_card_tab() {
            self.adjust_branch_scroll();
            return;
        }
        // 區域矮到一列都放不下時（Shell 開著、終端很矮）仍要讓 `offset`
        // 停在選取列上，不然會多捲一列，放大後選取列在畫面外。
        let visible = self.list_rows().max(1);
        if self.selected_index < self.offset {
            self.offset = self.selected_index;
        } else if self.selected_index >= self.offset + visible {
            self.offset = self.selected_index - visible + 1;
        }
    }

    /// 以「列」為單位捲動，`offset` 永遠對齊列首。
    fn adjust_branch_scroll(&mut self) {
        let cols = self.branch_columns();
        let rows = self.branch_visible_rows().max(1);
        let selected_row = self.selected_index / cols;
        let mut first_row = self.offset / cols;
        if selected_row < first_row {
            first_row = selected_row;
        } else if selected_row >= first_row + rows {
            first_row = selected_row + 1 - rows;
        }
        self.offset = first_row * cols;
    }

    /// 把選取的 issue/PR 及其 timeline entry 一併借出成單一值——這是
    /// `build_preview_content` 與 `PreviewInput::cache_key` 讀取的全部內容，
    /// 兩者不會因為讀到對方不知道的欄位而彼此失準。
    fn preview_input(&self, width: u16) -> PreviewInput<'_> {
        let (number, kind) = self
            .selected_number_and_kind()
            .unwrap_or((0, GhItemKind::Issue));
        let idx = self.actual_index(self.selected_index);
        let item = match self.active_tab {
            GitHubTab::Issues => self.issues.get(idx).map(|issue| SelectedItem {
                title: issue.title.as_str(),
                state: issue.state.as_str(),
                author: issue.author.login.as_str(),
                labels: issue.labels.as_slice(),
                body: issue.body.as_str(),
                url: issue.url.as_str(),
                extra: SelectedItemExtra::Issue {
                    parent: issue.parent.as_ref(),
                    sub_issues: issue.sub_issues.as_slice(),
                },
            }),
            GitHubTab::PullRequests => self.pull_requests.get(idx).map(|pr| SelectedItem {
                title: pr.title.as_str(),
                state: pr.state.as_str(),
                author: pr.author.login.as_str(),
                labels: pr.labels.as_slice(),
                body: pr.body.as_str(),
                url: pr.url.as_str(),
                extra: SelectedItemExtra::PullRequest {
                    base_ref_name: pr.base_ref_name.as_str(),
                    head_ref_name: pr.head_ref_name.as_str(),
                    diff_stat: pr.diff_stat,
                },
            }),
            GitHubTab::Branches | GitHubTab::Ci => None,
        };
        PreviewInput {
            tab: self.active_tab,
            number,
            width,
            body_rev: self.body_rev,
            entry: self.timeline.get(&(kind, number)),
            expand_commits: self.expand_commits,
            diff_stat_thresholds: self.diff_stat_thresholds,
            item,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::WHEEL_LINES;
    use crate::color::MUTED_FG;
    use ratatui::{backend::TestBackend, Terminal};

    use crate::event::UserEventWithCount;
    use crate::github::{
        DiffStat, GhAuthor, GhCommit, GhReviewComment, GhReviewCommentConn, GhStatusCheckRollup,
        GhTimelineItem, Mergeable, ReviewSummary,
    };

    use super::preview::build_preview_content;

    const TERM_W: u16 = 60;
    const TERM_H: u16 = 20;
    const LAST_MARKER: &str = "尾端標記";

    /// `App` 在 view 開／關之間交接資料靠的就是這個 round-trip：
    /// 建構子放進去什麼，`take_data` 就該原封不動交還什麼。
    #[test]
    fn take_data_round_trips_everything_the_view_was_constructed_with() {
        let issue = GhIssue {
            number: 7,
            title: "t".to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: "alice".to_string(),
            },
            created_at: String::new(),
            body: "b".to_string(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            parent: None,
            sub_issues: Vec::new(),
        };
        let data = GitHubData {
            issues: vec![issue],
            pull_requests: Vec::new(),
            state_filter: StateFilter::Closed,
            issues_next_cursor: Some("cursor-a".to_string()),
            prs_next_cursor: None,
        };
        let (tx, _rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, data, tx);

        let taken = view.take_data();

        assert_eq!(taken.issues.len(), 1);
        assert_eq!(taken.issues[0].number, 7);
        assert!(taken.pull_requests.is_empty());
        assert_eq!(taken.state_filter, StateFilter::Closed);
        assert_eq!(taken.issues_next_cursor.as_deref(), Some("cursor-a"));
        assert_eq!(taken.prs_next_cursor, None);
    }

    /// 資料跟目前持有的一模一樣時（背景 auto-refresh 的常態），游標仍然要
    /// 換新——沿用舊游標會讓「載入更多」拿過期游標重複抓同一頁。
    #[test]
    fn update_data_refreshes_cursor_even_when_items_are_unchanged() {
        let data = GitHubData {
            issues_next_cursor: Some("cursor-a".to_string()),
            ..Default::default()
        };
        let (tx, _rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, data, tx);

        view.update_data(Vec::new(), Vec::new(), Some("cursor-b".to_string()), None);

        assert_eq!(
            view.next_cursor(GhItemKind::Issue).as_deref(),
            Some("cursor-b")
        );
    }

    /// 帶快取重開也在重抓中（#142）：header 要顯示「重新抓取中」。
    #[test]
    fn new_with_cached_data_starts_loading() {
        let view = view_with_body("body".to_string());

        assert!(matches!(view.load_state, LoadState::Loading));
    }

    /// 帶快取重抓失敗：列表保留、錯誤走 flash，不能因置中錯誤訊息只在
    /// 列表空時才畫而被靜默吞掉。
    #[test]
    fn set_error_with_cached_list_keeps_list_and_flashes() {
        let mut view = view_with_body("body".to_string());

        view.set_error("boom".to_string());

        assert!(matches!(view.load_state, LoadState::Idle));
        assert_eq!(view.flash_message, Some(("boom".to_string(), true)));
        assert!(render_to_string(&mut view).contains("boom"));
    }

    #[test]
    fn set_error_with_empty_list_shows_error_state() {
        let (tx, _rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, GitHubData::default(), tx);

        view.set_error("boom".to_string());

        assert!(matches!(view.load_state, LoadState::Error(ref m) if m == "boom"));
        assert!(view.flash_message.is_none());
    }

    /// 每一行原始內容在 preview 寬度下都會折行好幾次的長 body——這正是
    /// 舊版「先切片再折行」程式碼會出錯的情況。
    fn long_body() -> String {
        let mut body = String::new();
        for i in 0..10 {
            body.push_str(&format!("第{i}行內容刻意寫得很長好觸發折行折行折行折行\n"));
        }
        body.push_str(LAST_MARKER);
        body
    }

    fn view_with_long_body() -> GitHubView<'static> {
        view_with_body(long_body())
    }

    fn view_with_body(body: String) -> GitHubView<'static> {
        view_with_body_and_rx(body).0
    }

    /// 跟 `view_with_body` 一樣，但保留 `rx`——要斷言「送出了什麼事件」的
    /// 測試才需要，`view_with_body` 內部把它丟掉是因為多數測試只在乎渲染
    /// 結果，用不到。
    fn view_with_body_and_rx(
        body: String,
    ) -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let pr = GhPullRequest {
            number: 1,
            title: "t".to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: "alice".to_string(),
            },
            head_ref_name: "topic".to_string(),
            head_owner: None,
            head_ref_oid: "deadbeef".to_string(),
            base_ref_name: "main".to_string(),
            is_draft: false,
            head_branch_deletable: true,
            body,
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            linked_issues: Vec::new(),
            diff_stat: DiffStat::default(),
            ci: None,
        };

        let (tx, rx) = Sender::channel_for_test();
        let data = GitHubData {
            pull_requests: vec![pr],
            ..Default::default()
        };
        let mut view = GitHubView::new(View::Default, data, tx);
        view.active_tab = GitHubTab::PullRequests;
        // 正式預設是收合；多數測試要逐筆斷言 commit／check，所以 fixture 先展開。
        // 預設值本身由 `new_view_collapses_commits_and_ci_by_default` 釘住。
        view.expand_commits = true;
        (view, rx)
    }

    /// 已載入一頁、CI 狀態是 PENDING 的 PR#1——多數刷新測試的共同起點。
    fn load_pending_commit(view: &mut GitHubView<'_>) {
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_commit("aaaaaaa", "PENDING")], None),
        );
    }

    /// 模擬按 r 刷新，但清單內容沒變——走 `update_data` 的 early-return
    /// 分支，`refresh_selected_timeline` 才會被觸發。
    fn refresh_with_unchanged_data(view: &mut GitHubView<'_>) {
        let issues = view.issues.clone();
        let pull_requests = view.pull_requests.clone();
        view.update_data(issues, pull_requests, None, None);
    }

    fn render_to_string(view: &mut GitHubView<'_>) -> String {
        render_to_string_at_width(view, TERM_W)
    }

    /// 跟 `render_to_string` 一樣，但欄寬可調——labels 的寬度測試需要比
    /// 標準 60 欄更寬的畫面，才不會連 label 名稱本身都被切斷。
    fn render_to_string_at_width(view: &mut GitHubView<'_>, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, TERM_H)).unwrap();
        terminal
            .draw(|f| {
                let area = f.area();
                view.render(f, area, 0);
            })
            .unwrap();
        // `TestBackend` 的 Display 會跳過雙寬字元後面接的空白填充格，
        // 所以 CJK 文字讀回來會是連續的。
        terminal.backend().to_string()
    }

    #[test]
    fn preview_scrolls_all_the_way_to_the_last_line() {
        let mut view = view_with_long_body();
        // 第一次 render 會填入 `last_preview_len`（視覺行數）。
        render_to_string(&mut view);
        // 要求遠超過實際內容的捲動量；render 會把它限制在底端。
        view.preview_offset = usize::MAX / 2;
        let screen = render_to_string(&mut view);

        assert!(
            screen.contains(LAST_MARKER),
            "bottom of the body must be reachable, got:\n{screen}"
        );
    }

    #[test]
    fn preview_offset_is_clamped_to_visual_lines() {
        let mut view = view_with_long_body();
        render_to_string(&mut view);
        let total = view.last_preview_len;

        view.preview_offset = usize::MAX / 2;
        render_to_string(&mut view);

        let expected = total.saturating_sub(view.preview_height);
        assert_eq!(view.preview_offset, expected);

        // 限制範圍算的必須是折行後的行數，不是原始行數。跟 cache 自己的
        // 原始行數比對，才是這個測試真正有威力的地方：舊版用邏輯行計算，
        // 會讓兩者算出一樣的值。
        let source_lines = view.preview_cache.lines().len();
        assert!(
            total > source_lines,
            "last_preview_len must count wrapped lines ({total}) not source lines ({source_lines})"
        );
    }

    fn timeline_page(items: Vec<GhTimelineItem>, next_cursor: Option<String>) -> GhTimelinePage {
        GhTimelinePage {
            items,
            next_cursor,
            mergeable: None,
            ci_checks: Vec::new(),
            review_summary: ReviewSummary::default(),
            ci_rows: Vec::new(),
        }
    }

    fn ci_check(name: &str, state: crate::github::CheckState) -> crate::github::GhCheck {
        crate::github::GhCheck {
            name: name.to_string(),
            state,
            run_id: None,
        }
    }

    fn ci_page(
        items: Vec<GhTimelineItem>,
        next_cursor: Option<String>,
        ci_checks: Vec<crate::github::GhCheck>,
    ) -> GhTimelinePage {
        GhTimelinePage {
            ci_checks,
            ..timeline_page(items, next_cursor)
        }
    }

    /// 按 `z` 時 CI 區塊跟 commit 一起收合：展開列出每個 check，收合變成
    /// 一行計數加色塊。
    #[test]
    fn ci_checks_render_and_collapse_with_the_commit_toggle() {
        use crate::github::CheckState::{Failed, Passed};
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_commit("aaaaaaa", "FAILURE")],
                None,
                vec![ci_check("lint", Failed), ci_check("test", Passed)],
            ),
        );
        let screen = render_to_string(&mut view);
        assert!(screen.contains("✗ lint"), "got:\n{screen}");
        assert!(screen.contains("✓ test"), "got:\n{screen}");

        view.toggle_commit_log();
        let screen = render_to_string(&mut view);
        assert!(screen.contains("▸ 2 個 check ▮▮"), "got:\n{screen}");
        assert!(!screen.contains("✗ lint"), "got:\n{screen}");
    }

    /// review 摘要只在首頁採用，且不隨 `z` 收合；沒有 thread 就不畫。
    #[test]
    fn review_summary_renders_and_survives_the_commit_toggle() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            GhTimelinePage {
                review_summary: ReviewSummary {
                    threads: 2,
                    answered: 1,
                },
                ..timeline_page(vec![timeline_commit("aaaaaaa", "SUCCESS")], None)
            },
        );
        let screen = render_to_string(&mut view);
        assert!(screen.contains("review：2 / done：1"), "got:\n{screen}");

        view.toggle_commit_log();
        let screen = render_to_string(&mut view);
        assert!(screen.contains("review：2 / done：1"), "got:\n{screen}");

        // 載入更多的頁面帶 `{0, 0}`，不能把首頁的摘要清掉
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            timeline_page(Vec::new(), None),
        );
        let screen = render_to_string(&mut view);
        assert!(screen.contains("review：2 / done：1"), "got:\n{screen}");
    }

    /// 先 render 一次讓 preview cache 暖起來，回傳 leading 起點（header 之後、
    /// CI／commit 區塊開始處）的視覺行號。捲動補償靠這個值判斷使用者在看
    /// header 還是其下的內容，冷快取不補償。
    fn warm_leading_start(view: &mut GitHubView<'_>) -> usize {
        render_to_string(view);
        view.preview_cache
            .leading_start(view.active_tab, 1)
            .expect("cache must be warm for the selected item")
    }

    /// 載入更多讓 commit 區塊從 2 行長到 4 行。畫面順序是 CI（4 行）、commit
    /// （2 行）、Body：頂端在 CI 或 commit 區塊內時，上面的內容沒動，不補；
    /// 頂端在 Body 以下時，整段被往下推，`preview_offset` 要跟著位移，不然畫面
    /// 會往上跳。
    #[test]
    fn loading_more_commits_shifts_preview_offset_only_below_the_commit_block() {
        use crate::github::CheckState::Passed;
        // (停在哪一行, 預期位移)；0 = CI 第一行、2 = CI 最後一行（共 4 行）、
        // 4 = commit 第一行（分隔線）、5 = commit 最後一行、6 以下是 Body
        for (rel, shift) in [(0, 0), (3, 0), (4, 0), (5, 0), (6, 2), (8, 2)] {
            let mut view = view_with_body("body".to_string());
            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                None,
                ci_page(
                    vec![timeline_commit("aaaaaaa", "SUCCESS")],
                    Some("cursor".to_string()),
                    vec![
                        ci_check("a", Passed),
                        ci_check("b", Passed),
                        ci_check("c", Passed),
                    ],
                ),
            );
            let start = warm_leading_start(&mut view);
            view.preview_offset = start + rel;

            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                Some("cursor".to_string()),
                timeline_page(
                    vec![
                        timeline_commit("bbbbbbb", "SUCCESS"),
                        timeline_commit("ccccccc", "SUCCESS"),
                    ],
                    None,
                ),
            );

            assert_eq!(view.preview_offset, start + rel + shift, "rel={rel}");
        }
    }

    /// CI 只有首頁會查：載入更多的頁面帶的是空清單，不能覆寫既有的 check，
    /// 也就不會讓 CI 區塊塌掉、把視窗位置帶歪。
    #[test]
    fn loading_more_keeps_the_existing_ci_checks() {
        use crate::github::CheckState::{Failed, Passed};
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_comment("a", "one")],
                Some("cursor".to_string()),
                vec![ci_check("a", Passed), ci_check("b", Passed)],
            ),
        );
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 10;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            ci_page(Vec::new(), None, Vec::new()),
        );
        let entry = &view.timeline[&(GhItemKind::PullRequest, 1)];
        assert_eq!(entry.ci_checks.len(), 2);
        assert_eq!(view.preview_offset, start + 10);

        // 就算載入更多的頁面帶了 check，也不採用
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            ci_page(Vec::new(), None, vec![ci_check("z", Failed)]),
        );
        let entry = &view.timeline[&(GhItemKind::PullRequest, 1)];
        assert_eq!(
            entry.ci_checks,
            [ci_check("a", Passed), ci_check("b", Passed)]
        );
    }

    /// 載入更多時使用者還在看 header（長 body、短 timeline 也會走到 near-bottom）：
    /// 視窗頂端在 leading 起點之上，新 commit 區塊插在它下面，不能補償。
    #[test]
    fn loading_more_does_not_shift_preview_offset_while_viewing_header() {
        let mut view = view_with_long_body();
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_comment("a", "one")],
                Some("cursor".to_string()),
            ),
        );
        let start = warm_leading_start(&mut view);
        assert!(start > 2, "header must be at least three rows tall");
        view.preview_offset = 2;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            timeline_page(vec![timeline_commit("aaaaaaa", "SUCCESS")], None),
        );

        assert_eq!(view.preview_offset, 2);
    }

    /// 載入更多時使用者正在讀 body：新出現的 commit 區塊（分隔線 + 1 行）
    /// 插在 body 上方，body 被往下推，`preview_offset` 要跟著位移。
    #[test]
    fn loading_more_shifts_preview_offset_while_viewing_body() {
        let mut view = view_with_long_body();
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_comment("a", "one")],
                Some("cursor".to_string()),
            ),
        );
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 5;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            timeline_page(vec![timeline_commit("aaaaaaa", "SUCCESS")], None),
        );

        assert_eq!(view.preview_offset, start + 5 + 2);
    }

    /// 刷新（`after: None`）時 CI 行數變多：使用者正在看留言區，
    /// 下面的內容被往下推，`preview_offset` 要跟著位移。
    #[test]
    fn refreshing_shifts_preview_offset_when_ci_block_grows() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_comment("a", "one")],
                None,
                vec![ci_check("a", Passed)],
            ),
        );
        let start = warm_leading_start(&mut view);
        // CI 區塊（分隔線 + 1）之下
        view.preview_offset = start + 2 + 3;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_comment("a", "one")],
                None,
                vec![
                    ci_check("a", Passed),
                    ci_check("b", Passed),
                    ci_check("c", Passed),
                ],
            ),
        );

        assert_eq!(view.preview_offset, start + 2 + 3 + 2);
    }

    /// 重跑中的 check 暫時消失，CI 區塊縮小：補償量是負的。
    #[test]
    fn refreshing_shifts_preview_offset_back_when_ci_block_shrinks() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_comment("a", "one")],
                None,
                vec![ci_check("a", Passed), ci_check("b", Passed)],
            ),
        );
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 10;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(vec![timeline_comment("a", "one")], None, Vec::new()),
        );

        assert_eq!(view.preview_offset, start + 10 - 3);
    }

    /// 視窗頂端停在 CI 區塊最後一行，刷新後 CI 縮短：夾在 CI 區塊末端，也就是
    /// commit 區塊的分隔線，不會越過它。
    #[test]
    fn refreshing_clamps_preview_offset_when_ci_block_shrinks_above_it() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                ],
                None,
                vec![
                    ci_check("a", Passed),
                    ci_check("b", Passed),
                    ci_check("c", Passed),
                ],
            ),
        );
        let start = warm_leading_start(&mut view);
        // CI 區塊 4 行、commit 區塊 2 行；停在 CI 最後一行
        view.preview_offset = start + 3;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                ],
                None,
                vec![ci_check("a", Passed)],
            ),
        );

        // CI 縮成 2 行，之後就是 commit 區塊的分隔線
        assert_eq!(view.preview_offset, start + 2);
    }

    /// 收合後 CI 區塊從無到有是「分隔線 + 一行摘要」= 2 行，不是 check 筆數。
    #[test]
    fn refreshing_shifts_preview_offset_by_the_collapsed_ci_block_height() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_comment("a", "one")], None),
        );
        view.toggle_commit_log();
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 1;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_comment("a", "one")],
                None,
                vec![
                    ci_check("a", Passed),
                    ci_check("b", Passed),
                    ci_check("c", Passed),
                ],
            ),
        );

        assert_eq!(view.preview_offset, start + 1 + 2);
    }

    /// 刷新讓 CI 從 1 個 check 變 2 個（CI 區塊 2→3 行）。頂端在 CI 區塊內，
    /// 上面的內容沒動，不補；頂端在 commit 區塊內，commit 被 CI 往下推，要補。
    #[test]
    fn refreshing_shifts_preview_offset_inside_commit_block_but_not_inside_ci_block() {
        use crate::github::CheckState::Passed;
        // 0、1 = CI 區塊（分隔線 + 1 個 check）；2、3 = commit 區塊
        for (rel, shift) in [(0, 0), (1, 0), (2, 1), (3, 1)] {
            let mut view = view_with_body("body".to_string());
            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                None,
                ci_page(
                    vec![timeline_commit("aaaaaaa", "SUCCESS")],
                    None,
                    vec![ci_check("a", Passed)],
                ),
            );
            let start = warm_leading_start(&mut view);
            view.preview_offset = start + rel;

            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                None,
                ci_page(
                    vec![timeline_commit("aaaaaaa", "SUCCESS")],
                    None,
                    vec![ci_check("a", Passed), ci_check("b", Passed)],
                ),
            );

            assert_eq!(view.preview_offset, start + rel + shift, "rel={rel}");
        }
    }

    /// 收合後 leading 區塊固定是「分隔線 + 一行摘要」×2，check 筆數變動
    /// 不改變高度，`preview_offset` 不動。
    #[test]
    fn refreshing_does_not_shift_preview_offset_when_collapsed() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                None,
                vec![ci_check("a", Passed)],
            ),
        );
        view.toggle_commit_log();
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 4 + 3;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                None,
                vec![
                    ci_check("a", Passed),
                    ci_check("b", Passed),
                    ci_check("c", Passed),
                ],
            ),
        );

        assert_eq!(view.preview_offset, start + 4 + 3);
    }

    #[test]
    fn preview_cache_invalidates_when_comments_load_empty() {
        // body 短一點，讓留言區段不用捲動就在畫面上。
        let mut view = view_with_body("short".to_string());
        let screen = render_to_string(&mut view);
        assert!(screen.contains("載入留言中"), "got:\n{screen}");

        // 零則留言，但*已載入*——項目數量仍是 0，所以只有 stage 能區分
        // 這跟 pending 狀態的差別。
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(Vec::new(), None),
        );
        let screen = render_to_string(&mut view);

        assert!(
            !screen.contains("載入留言中"),
            "preview must leave the loading state, got:\n{screen}"
        );
        assert!(screen.contains("沒有留言"), "got:\n{screen}");
    }

    fn timeline_comment(login: &str, body: &str) -> GhTimelineItem {
        GhTimelineItem::IssueComment {
            body: body.to_string(),
            created_at: "2026-07-27".to_string(),
            author: Some(GhAuthor {
                login: login.to_string(),
            }),
        }
    }

    fn timeline_commit(oid: &str, state: &str) -> GhTimelineItem {
        GhTimelineItem::PullRequestCommit {
            commit: GhCommit {
                abbreviated_oid: oid.to_string(),
                message_headline: format!("headline for {oid}"),
                status_check_rollup: Some(GhStatusCheckRollup {
                    state: state.to_string(),
                }),
            },
        }
    }

    /// `submitted_at: None` 代表 PENDING（尚未送出的草稿），會被
    /// `TimelineBlock::from_gh` 過濾掉——測試 PENDING 過濾時傳 `None`。
    fn timeline_review(
        login: &str,
        state: &str,
        submitted_at: Option<&str>,
        body: &str,
        comments: Vec<GhReviewComment>,
    ) -> GhTimelineItem {
        GhTimelineItem::PullRequestReview {
            state: state.to_string(),
            body: body.to_string(),
            submitted_at: submitted_at.map(str::to_string),
            author: Some(GhAuthor {
                login: login.to_string(),
            }),
            comments: GhReviewCommentConn {
                total_count: comments.len(),
                nodes: comments,
            },
        }
    }

    fn review_comment(path: &str, line: Option<u32>, body: &str) -> GhReviewComment {
        GhReviewComment {
            id: format!("{path}:{line:?}"),
            path: path.to_string(),
            line,
            original_line: line,
            outdated: false,
            body: body.to_string(),
            resolved: false,
            replies: 0,
            reply_to: None,
        }
    }

    /// 按 r 刷新（清單沒變，走 `update_data` early-return 分支）要對已載入
    /// 的選取項目送出一個新的 `LoadGitHubTimeline` 首頁請求。
    #[test]
    fn refresh_selected_timeline_requests_a_fresh_first_page() {
        let (mut view, rx) = view_with_body_and_rx("body".to_string());
        load_pending_commit(&mut view);

        refresh_with_unchanged_data(&mut view);

        let events: Vec<AppEvent> = rx.try_iter().collect();
        assert!(
            events.iter().any(|e| matches!(
                e,
                AppEvent::LoadGitHubTimeline {
                    number: 1,
                    kind: GhItemKind::PullRequest,
                    after: None,
                    ..
                }
            )),
            "got: {events:?}"
        );
    }

    /// 刷新請求送出後、回應還沒回來前，畫面必須維持原本的內容——不能塌成
    /// 「(loading comments…)」，這正是這次改動存在的理由（相對於 remove
    /// entry 的做法會讓 render.rs 的捲動 clamp 把捲動位置永久夾死）。
    #[test]
    fn refresh_selected_timeline_keeps_old_content_visible_while_in_flight() {
        let (mut view, _rx) = view_with_body_and_rx("body".to_string());
        load_pending_commit(&mut view);

        refresh_with_unchanged_data(&mut view);

        let screen = render_to_string(&mut view);
        assert!(screen.contains("aaaaaaa"), "got:\n{screen}");
        assert!(!screen.contains("載入留言中"), "got:\n{screen}");
    }

    #[test]
    fn refresh_selected_timeline_skips_when_load_more_in_flight() {
        let (mut view, rx) = view_with_body_and_rx("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_commit("aaaaaaa", "PENDING")],
                Some("cursor".to_string()),
            ),
        );
        view.timeline
            .get_mut(&(GhItemKind::PullRequest, 1))
            .unwrap()
            .loading_more = true;

        refresh_with_unchanged_data(&mut view);

        assert!(rx.try_iter().next().is_none());
    }

    #[test]
    fn refresh_selected_timeline_skips_when_refresh_already_in_flight() {
        let (mut view, rx) = view_with_body_and_rx("body".to_string());
        load_pending_commit(&mut view);
        view.timeline
            .get_mut(&(GhItemKind::PullRequest, 1))
            .unwrap()
            .refreshing = true;

        refresh_with_unchanged_data(&mut view);

        assert!(rx.try_iter().next().is_none());
    }

    /// 逼出定稿設計的那個 bug 的迴歸測試：一個「載入更多」請求跟一個刷新
    /// 請求同時在飛，回應交錯抵達時不能遺失或重複 commit——`after` 是不是
    /// `None` 才是「這是不是第一頁」的準則，不能靠 `loading_more` 猜。
    #[test]
    fn interleaved_refresh_and_load_more_responses_do_not_corrupt_items() {
        let (mut view, _rx) = view_with_body_and_rx("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_commit("aaaaaaa", "PENDING")],
                Some("cursor-a".to_string()),
            ),
        );
        // 模擬「載入更多」已經發出請求
        view.timeline
            .get_mut(&(GhItemKind::PullRequest, 1))
            .unwrap()
            .loading_more = true;

        // 刷新的回應先落地（after: None ⇒ 完整第一頁，整批替換）
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                Some("cursor-a".to_string()),
            ),
        );
        assert_eq!(
            view.timeline[&(GhItemKind::PullRequest, 1)].items.len(),
            1,
            "刷新回應必須整批替換，不能疊加在舊內容後面"
        );

        // 載入更多的回應後落地（after: Some(cursor-a) ⇒ 續接在剛才那批之後）
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor-a".to_string()),
            timeline_page(vec![timeline_commit("bbbbbbb", "PENDING")], None),
        );
        assert_eq!(
            view.timeline[&(GhItemKind::PullRequest, 1)].items.len(),
            2,
            "load more 回應必須續接在刷新後的內容上，不能遺失也不能重複"
        );
    }

    #[test]
    fn append_timeline_items_replaces_on_first_page_and_extends_on_continuation() {
        let (mut view, _rx) = view_with_body_and_rx("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_comment("a", "one")], None),
        );
        assert_eq!(view.timeline[&(GhItemKind::PullRequest, 1)].rev, 1);

        // after: None ⇒ 替換，不是疊加
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_comment("b", "two")], None),
        );
        let entry = &view.timeline[&(GhItemKind::PullRequest, 1)];
        assert_eq!(entry.items.len(), 1);
        assert_eq!(entry.rev, 2);

        // after: Some(..) ⇒ 續接
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            timeline_page(vec![timeline_comment("c", "three")], None),
        );
        let entry = &view.timeline[&(GhItemKind::PullRequest, 1)];
        assert_eq!(entry.items.len(), 2);
        assert_eq!(entry.rev, 3);
    }

    /// commit block 畫在 Body 之前。載入更多把新 commit 插進正在
    /// 檢視的項目時，等於在使用者視窗上方塞進新內容——`preview_offset`
    /// 必須跟著位移，畫面才不會因為視窗上方多出內容而往回跳。
    #[test]
    fn loading_more_commits_shifts_preview_offset_to_keep_scroll_position() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_comment("a", "one")],
                Some("cursor".to_string()),
            ),
        );

        let start = warm_leading_start(&mut view);
        view.preview_offset = start;

        // 續接第二頁，這頁帶了兩個新 commit——commit block 從無到有，
        // 佔掉 1 條分隔線 + 2 行 commit（展開模式）。
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            Some("cursor".to_string()),
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_commit("bbbbbbb", "SUCCESS"),
                ],
                None,
            ),
        );

        assert_eq!(view.preview_offset, start + 3);
    }

    /// 首次載入落地時，CI／commit 區塊從無到有，插在 Body 之前：使用者趁
    /// timeline 還沒回來就已經往下讀 Body 的話，Body 被往下推（CI、commit
    /// 各 2 行），`preview_offset` 要跟著位移。
    #[test]
    fn first_load_shifts_preview_offset_while_viewing_body() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 1;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                None,
                vec![ci_check("a", Passed)],
            ),
        );

        assert_eq!(view.preview_offset, start + 1 + 4);
    }

    /// 首次載入時使用者還在看 header：leading 區塊插在它下面，不補償。
    #[test]
    fn first_load_does_not_shift_preview_offset_while_viewing_header() {
        let mut view = view_with_body("body".to_string());
        let start = warm_leading_start(&mut view);
        assert!(start > 0);
        view.preview_offset = start - 1;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                None,
                vec![ci_check("a", crate::github::CheckState::Passed)],
            ),
        );

        assert_eq!(view.preview_offset, start - 1);
    }

    /// 刷新時視窗頂端在 header 內（leading 起點之上），新出現的 commit 區塊
    /// 插在它下面，`preview_offset` 不該被補償邏輯動到。
    #[test]
    fn refreshing_first_page_does_not_shift_preview_offset_while_viewing_header() {
        let mut view = view_with_long_body();
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_comment("a", "one")], None),
        );
        let start = warm_leading_start(&mut view);
        assert!(start > 2, "header must be at least three rows tall");
        view.preview_offset = 2;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                ],
                None,
            ),
        );

        assert_eq!(view.preview_offset, 2);
    }

    /// 刷新時使用者正在讀 body：新出現的 commit 區塊（分隔線 + 1 行）插在
    /// body 上方，`preview_offset` 要跟著位移。
    #[test]
    fn refreshing_first_page_shifts_preview_offset_while_viewing_body() {
        let mut view = view_with_long_body();
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_comment("a", "one")], None),
        );
        let start = warm_leading_start(&mut view);
        view.preview_offset = start + 5;

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                ],
                None,
            ),
        );

        assert_eq!(view.preview_offset, start + 5 + 2);
    }

    /// `item_count`／`mergeable` 都沒變，只有 CI 狀態換了——沒有 `rev`
    /// 欄位，`PreviewKey` 會判定「跟上次一樣」，直接命中舊 cache，畫面
    /// 紋風不動。這裡刻意走 `render_to_string`（進到
    /// `PreviewCache::get_or_build`），不能直接呼叫 pure function
    /// `build_preview_content`，否則沒有 `rev` 這條測試也會綠。
    #[test]
    fn preview_cache_invalidates_when_ci_status_changes_with_same_item_count() {
        let mut view = view_with_body("body".to_string());
        load_pending_commit(&mut view);
        let screen = render_to_string(&mut view);
        assert!(screen.contains('●'), "got:\n{screen}");

        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_commit("aaaaaaa", "SUCCESS")], None),
        );
        let screen = render_to_string(&mut view);
        assert!(screen.contains('✓'), "got:\n{screen}");
        assert!(!screen.contains('●'), "got:\n{screen}");
    }

    /// 背景刷新失敗不該把已顯示的內容換成錯誤訊息——`build_timeline` 的
    /// `Error` 分支不看 `items`，這正是 `refreshing` 獨立於 `state` 想避免
    /// 的那種畫面塌陷，只是換成從失敗路徑發生。首次載入失敗（沒有內容可
    /// 保留）不受這條規則影響，另外測。
    #[test]
    fn refresh_failure_does_not_clear_already_loaded_content() {
        let mut view = view_with_body("body".to_string());
        load_pending_commit(&mut view);

        view.set_timeline_error(1, GhItemKind::PullRequest, "boom".to_string());

        let screen = render_to_string(&mut view);
        assert!(screen.contains("aaaaaaa"), "got:\n{screen}");
        assert!(!screen.contains("留言載入失敗"), "got:\n{screen}");
    }

    /// 首次載入（還沒有任何內容）失敗時，沒有東西可保留，必須整頁報錯。
    #[test]
    fn first_load_failure_shows_the_error_notice() {
        let mut view = view_with_body("body".to_string());

        view.set_timeline_error(1, GhItemKind::PullRequest, "boom".to_string());

        let screen = render_to_string(&mut view);
        assert!(screen.contains("留言載入失敗"), "got:\n{screen}");
    }

    /// `set_timeline_error` 這個修正的迴歸測試：漏了重置 `refreshing`，
    /// 一次刷新失敗會讓這個項目從此按 r 永遠被 guard 擋掉。
    #[test]
    fn refresh_after_previous_failure_is_not_blocked() {
        let (mut view, rx) = view_with_body_and_rx("body".to_string());
        load_pending_commit(&mut view);
        view.set_timeline_error(1, GhItemKind::PullRequest, "boom".to_string());

        refresh_with_unchanged_data(&mut view);

        let events: Vec<AppEvent> = rx.try_iter().collect();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, AppEvent::LoadGitHubTimeline { .. })),
            "got: {events:?}"
        );
    }

    /// 乙版（原地替換）存在的頭號理由：甲版（remove entry）會被
    /// `render.rs` 的捲動 clamp 永久夾死，這條測試直接釘住不會發生。
    #[test]
    fn update_data_early_return_does_not_reset_scroll_position() {
        let mut view = view_with_long_body();
        render_to_string(&mut view);
        view.preview_offset = view.last_preview_len / 2;
        // 先 render 一次讓 clamp 穩定下來，才抓真正的基準值——不然基準值
        // 本身可能還沒被 clamp 過，第二次 render 才第一次夾，會誤判成
        // 這次改動造成的位移。
        render_to_string(&mut view);
        let offset_before = view.preview_offset;
        assert!(offset_before > 0, "測試前提：捲動位置真的有移動過");

        refresh_with_unchanged_data(&mut view);
        render_to_string(&mut view);

        assert_eq!(view.preview_offset, offset_before);
    }

    #[test]
    fn dividers_are_colour_coded_by_section() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_commit("bbbbbbb", "SUCCESS"),
                    timeline_comment("a", "one"),
                    timeline_comment("b", "two"),
                ],
                None,
            ),
        );

        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let dividers: Vec<(char, Option<Color>)> = lines
            .iter()
            .filter_map(|l| {
                let text: String = l.spans.iter().map(|s| s.content.to_string()).collect();
                let first = text.chars().next()?;
                if first != '─' {
                    return None;
                }
                Some((first, l.style.fg))
            })
            .collect();

        assert_eq!(
            dividers,
            vec![
                // header → commit block（兩個 commit 集中在一起）：灰線
                ('─', Some(MUTED_FG)),
                // commit block → body
                ('─', Some(Section::Commit.color())),
                // body → 第一則留言
                ('─', Some(Section::Body.color())),
                // 第一則留言 → 第二則留言
                ('─', Some(Section::Comment.color())),
            ],
        );
    }

    /// block 分隔線的顏色——markdown 自己那條固定 MUTED_FG 的不算，
    /// 那條不是 `append_comment_lines` 畫的。
    fn block_divider_colors(lines: &[Line<'static>]) -> Vec<Option<Color>> {
        lines
            .iter()
            .filter(|l| {
                let text: String = l.spans.iter().map(|s| s.content.to_string()).collect();
                text.starts_with('─') && l.style.fg != Some(MUTED_FG)
            })
            .map(|l| l.style.fg)
            .collect()
    }

    /// 每條分隔線都寫出「下面是什麼」：header 下方依序是 CI、Commits、Body，
    /// 之後是 timeline 各 block 自己的 section 名稱。
    #[test]
    fn every_divider_is_labeled_with_the_section_below_it() {
        use crate::github::CheckState::Passed;
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                    timeline_review(
                        "reviewer",
                        "APPROVED",
                        Some("2026-08-30T12:00:00Z"),
                        "lgtm",
                        Vec::new(),
                    ),
                ],
                None,
                vec![ci_check("lint", Passed)],
            ),
        );

        let (lines, _, _) = build_preview_content(&view.preview_input(60));
        let labels: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .filter(|t| t.starts_with("── "))
            .map(|t| {
                t.trim_start_matches("── ")
                    .split(' ')
                    .next()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(labels, ["CI", "Commits", "內文", "留言", "Review"]);
    }

    /// 分隔線顏色來自它*之前*那個 block 的 section，所以 `Section::Review`
    /// 的顏色要在 review block *之後*還有其他 block 時才會被畫出來。
    #[test]
    fn review_block_divider_is_colour_coded() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_comment("a", "one"),
                    timeline_review(
                        "reviewer",
                        "APPROVED",
                        Some("2026-08-30T12:00:00Z"),
                        "lgtm",
                        Vec::new(),
                    ),
                    timeline_comment("b", "two"),
                ],
                None,
            ),
        );

        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        assert_eq!(
            block_divider_colors(&lines),
            vec![
                Some(Section::Body.color()),    // body → 第一則留言
                Some(Section::Comment.color()), // 第一則留言 → review block
                Some(Section::Review.color()),  // review block → 第二則留言
            ],
            "got:\n{lines:?}"
        );
    }

    /// 一則 review 連同它的行內留言只算*一個* block：只有一條 Review 色
    /// 分隔線，行內留言之間不會各自被切成獨立 block（那樣會多出好幾條
    /// 分隔線，把「這些留言屬於同一次 review」的關係拆散）。
    #[test]
    fn review_and_its_inline_comments_render_as_one_block() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_review(
                    "reviewer",
                    "APPROVED",
                    Some("2026-08-30T12:00:00Z"),
                    "looks good",
                    vec![
                        review_comment("src/a.rs", Some(10), "nit here"),
                        review_comment("src/b.rs", Some(20), "and here"),
                    ],
                )],
                None,
            ),
        );

        // 分隔線的顏色來自它*之前*那個 block 的 section（見
        // `dividers_are_colour_coded_by_section`），這裡唯一的 block 前面
        // 是初始值 `Section::Body`，所以直接數「不是 markdown 自己那條
        // 固定 MUTED_FG 分隔線」的數量——一個 block 只會有一條。
        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let block_dividers = block_divider_colors(&lines).len();
        assert_eq!(
            block_dividers, 1,
            "review + its inline comments must draw exactly one divider, got:\n{lines:?}"
        );
    }

    #[test]
    fn approved_review_renders_marker_author_state_and_body() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_review(
                    "reviewer",
                    "APPROVED",
                    Some("2026-08-30T12:00:00Z"),
                    "looks good",
                    Vec::new(),
                )],
                None,
            ),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains('✓'), "got:\n{screen}");
        assert!(screen.contains("@reviewer"), "got:\n{screen}");
        assert!(screen.contains("Approved"), "got:\n{screen}");
        assert!(screen.contains("looks good"), "got:\n{screen}");
    }

    #[test]
    fn inline_comment_renders_path_and_line() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_review(
                    "reviewer",
                    "COMMENTED",
                    Some("2026-08-30T12:00:00Z"),
                    "",
                    vec![review_comment(
                        "src/github.rs",
                        Some(604),
                        "missing a type here",
                    )],
                )],
                None,
            ),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("src/github.rs:604"), "got:\n{screen}");
        assert!(screen.contains("missing a type here"), "got:\n{screen}");
    }

    /// PENDING review（`submitted_at: None`，尚未送出的草稿）要被過濾掉；
    /// 一頁*只有* PENDING review 時仍要 fallback 到 `(no comments)`，跟
    /// 全 `Unknown` 節點是同一種情況。
    #[test]
    fn pending_review_is_filtered_and_falls_back_to_no_comments() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_review(
                    "reviewer",
                    "PENDING",
                    None,
                    "draft, not submitted yet",
                    Vec::new(),
                )],
                None,
            ),
        );

        let screen = render_to_string(&mut view);
        assert!(
            !screen.contains("draft, not submitted yet"),
            "PENDING review draft must not render, got:\n{screen}"
        );
        assert!(screen.contains("沒有留言"), "got:\n{screen}");
    }

    #[test]
    fn resolved_and_outdated_markers_appear_on_inline_comments() {
        let mut view = view_with_body("body".to_string());
        let mut resolved = review_comment("src/a.rs", Some(1), "fixed already");
        resolved.resolved = true;
        resolved.outdated = true;
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_review(
                    "reviewer",
                    "COMMENTED",
                    Some("2026-08-30T12:00:00Z"),
                    "",
                    vec![resolved],
                )],
                None,
            ),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("（已解決）"), "got:\n{screen}");
        assert!(screen.contains("（已過時）"), "got:\n{screen}");
    }

    #[test]
    fn review_comment_overflow_shows_remaining_count() {
        let mut view = view_with_body("body".to_string());
        let mut review = timeline_review(
            "reviewer",
            "COMMENTED",
            Some("2026-08-30T12:00:00Z"),
            "",
            vec![review_comment("src/a.rs", Some(1), "one")],
        );
        // totalCount 比實際帶回的 nodes 多——GraphQL 端只給了前 N 則。
        if let GhTimelineItem::PullRequestReview { comments, .. } = &mut review {
            comments.total_count = 4;
        }
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![review], None),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("（還有 3 則留言）"), "got:\n{screen}");
    }

    /// commit 集中成一個區塊：即使 API 回傳的時間序是 commit/comment 交錯，
    /// 展開模式下所有 commit 仍緊貼著彼此排在第一則留言之前，中間沒有
    /// 分隔線把它們切開。
    #[test]
    fn commits_are_grouped_together_before_the_first_comment() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("a", "one"),
                    timeline_commit("bbbbbbb", "SUCCESS"),
                    timeline_commit("ccccccc", "SUCCESS"),
                ],
                None,
            ),
        );

        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let texts: Vec<String> = lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
            .collect();

        let commit_positions: Vec<usize> = texts
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.contains("aaaaaaa") || t.contains("bbbbbbb") || t.contains("ccccccc")
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(commit_positions.len(), 3, "got: {texts:?}");
        // 三個 commit 緊貼彼此：中間沒有其他列（分隔線或留言）插進來。
        assert!(
            commit_positions.windows(2).all(|w| w[1] == w[0] + 1),
            "commits must be contiguous, got: {texts:?}"
        );

        let comment_index = texts.iter().position(|t| t.contains("one")).unwrap();
        assert!(
            commit_positions.iter().all(|&i| i < comment_index),
            "all commits must come before the comment, got: {texts:?}"
        );
    }

    /// commit 畫在 header 區，不再算進 timeline 區：只有 commit、沒有留言、
    /// 也沒有下一頁的 PR，timeline 確實是空的，要顯示「沒有留言」。
    #[test]
    fn commits_without_comments_and_without_next_page_show_no_comments_notice() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_commit("aaaaaaa", "SUCCESS")], None),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("沒有留言"), "got:\n{screen}");
    }

    /// timelineItems 是混合 connection：前 100 筆全是 commit、留言落在下一頁的
    /// 長命 PR 很常見，這時要提示還有更多，不能印出騙人的「沒有留言」。
    #[test]
    fn commits_without_comments_but_with_next_page_show_the_more_footer() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_commit("aaaaaaa", "SUCCESS")],
                Some("cursor".to_string()),
            ),
        );

        let screen = render_to_string(&mut view);
        assert!(!screen.contains("沒有留言"), "got:\n{screen}");
        assert!(screen.contains("還有更多留言"), "got:\n{screen}");
    }

    /// `z` 切換收合：頂端在 header 內不動；在 leading 區或 body 以下就捲回
    /// leading 起點，直接看到切換的結果。
    #[test]
    fn toggle_commit_log_snaps_preview_offset_to_leading_start() {
        use crate::github::CheckState::Passed;
        // (相對 leading 起點的行, 是否捲回起點)
        for (rel, snapped) in [(-1, false), (0, true), (3, true), (50, true)] {
            let mut view = view_with_long_body();
            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                None,
                ci_page(
                    vec![timeline_commit("aaaaaaa", "SUCCESS")],
                    None,
                    vec![ci_check("a", Passed), ci_check("b", Passed)],
                ),
            );
            let start = warm_leading_start(&mut view);
            let offset = start.checked_add_signed(rel).unwrap();
            view.preview_offset = offset;

            view.toggle_commit_log();

            let expected = if snapped { start } else { offset };
            assert_eq!(view.preview_offset, expected, "rel={rel}");
        }
    }

    /// 冷快取（這個項目還沒 render 過）沒有 leading 起點可比，維持原位。
    #[test]
    fn toggle_commit_log_keeps_preview_offset_on_a_cold_cache() {
        let mut view = view_with_body("body".to_string());
        view.preview_offset = 7;
        view.toggle_commit_log();
        assert_eq!(view.preview_offset, 7);
    }

    #[test]
    fn preview_cache_invalidates_when_more_comments_start_loading() {
        let mut view = view_with_body("short".to_string());
        // 已載入一頁，且還有下一頁可以載入。
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![timeline_comment("bob", "hi")],
                Some("cursor".to_string()),
            ),
        );
        let screen = render_to_string(&mut view);
        // 只取片段比對：在這個寬度下，完整的 footer 文字會折行。
        assert!(screen.contains("還有更多留言"), "got:\n{screen}");

        // 抓取下一頁只會改變 `loading_more`——項目數量沒變、stage 也沒變——
        // 所以 footer 只有在 key 有追蹤這個欄位時才會更新。
        view.preview_offset = usize::MAX / 2;
        view.maybe_load_more_timeline();
        let screen = render_to_string(&mut view);

        assert!(
            screen.contains("載入更多中"),
            "footer must follow loading_more, got:\n{screen}"
        );
    }

    fn view_with_issue(body: String) -> GitHubView<'static> {
        let issue = GhIssue {
            number: 1,
            title: "t".to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: "alice".to_string(),
            },
            created_at: String::new(),
            body,
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            parent: None,
            sub_issues: Vec::new(),
        };

        let (tx, _rx) = Sender::channel_for_test();
        let data = GitHubData {
            issues: vec![issue],
            ..Default::default()
        };
        let mut view = GitHubView::new(View::Default, data, tx);
        view.active_tab = GitHubTab::Issues;
        view.expand_commits = true;
        view
    }

    /// 正式預設：commit 與 CI 收合成一行摘要，按 `z` 才展開。
    #[test]
    fn new_view_collapses_commits_and_ci_by_default() {
        let (tx, _rx) = Sender::channel_for_test();
        let view = GitHubView::new(View::Default, GitHubData::default(), tx);
        assert!(!view.expand_commits);
    }

    /// Issues 分頁從 `TimelineEntry` 以下跟 PR 共用每一條程式碼路徑——
    /// 這個測試釘住了共用的 `timelineItems` 管線仍然跟 3b 之前一樣，
    /// 正確渲染 Issue 的 body 與留言。
    #[test]
    fn issue_timeline_renders_like_pr_timeline() {
        let mut view = view_with_issue("issue body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::Issue,
            None,
            timeline_page(vec![timeline_comment("carol", "issue comment")], None),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("issue body"), "got:\n{screen}");
        assert!(screen.contains("carol"), "got:\n{screen}");
        assert!(screen.contains("issue comment"), "got:\n{screen}");
    }

    #[test]
    fn empty_timeline_still_draws_the_body_divider() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(Vec::new(), None),
        );

        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let has_body_divider = lines.iter().any(|l| {
            let text: String = l.spans.iter().map(|s| s.content.to_string()).collect();
            text.starts_with('─') && l.style.fg == Some(Section::Body.color())
        });
        assert!(
            has_body_divider,
            "loaded-but-empty timeline must still draw the body divider, got: {lines:?}"
        );
    }

    /// 一頁全部都是 `TimelineItem::from_gh` 會丟棄的節點（無法辨識的
    /// `__typename`）時，必須 fallback 成跟真正空頁一樣的行為——過濾動作
    /// 發生在 `entry.items.is_empty()` 已經判定「不是空的」之*後*。
    #[test]
    fn all_unknown_timeline_still_draws_the_body_divider() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![GhTimelineItem::Unknown, GhTimelineItem::Unknown], None),
        );

        let screen = render_to_string(&mut view);
        assert!(screen.contains("沒有留言"), "got:\n{screen}");

        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let has_body_divider = lines.iter().any(|l| {
            let text: String = l.spans.iter().map(|s| s.content.to_string()).collect();
            text.starts_with('─') && l.style.fg == Some(Section::Body.color())
        });
        assert!(
            has_body_divider,
            "an all-Unknown page must still draw the body divider, got: {lines:?}"
        );
    }

    fn rendered_mergeable_marker(view: &GitHubView<'_>) -> Option<(String, Option<Color>)> {
        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        lines.iter().find_map(|l| {
            l.spans
                .iter()
                .find(|s| s.content.contains("可 merge") || s.content.contains("有衝突"))
                .map(|s| (s.content.to_string(), s.style.fg))
        })
    }

    #[test]
    fn mergeable_state_renders_into_the_base_head_line() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            GhTimelinePage {
                mergeable: Some(Mergeable::Conflicting),
                ..timeline_page(Vec::new(), None)
            },
        );
        assert_eq!(
            rendered_mergeable_marker(&view),
            Some(("  （有衝突）".to_string(), Some(Color::Red)))
        );
    }

    /// 行數來自 PR 清單本身（`pr.diff_stat`），不是 timeline——不用先
    /// `append_timeline_items` 就該渲染出來。
    #[test]
    fn diff_stat_renders_into_the_base_head_line() {
        let mut view = view_with_body("body".to_string());
        view.pull_requests[0].diff_stat = DiffStat {
            additions: 600,
            deletions: 71,
        };
        let (lines, _, _) = build_preview_content(&view.preview_input(40));
        let rendered: String = lines
            .iter()
            .find(|l| l.spans.iter().any(|s| s.content.contains("←")))
            .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
            .unwrap_or_default();
        assert!(
            rendered.contains("+600") && rendered.contains("-71") && rendered.contains("=671"),
            "base ← head line must carry the diff stat, got: {rendered:?}"
        );
    }

    #[test]
    fn collapsing_commits_replaces_them_with_a_summary() {
        let mut view = view_with_body("body".to_string());
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(
                vec![
                    timeline_commit("aaaaaaa", "SUCCESS"),
                    timeline_comment("carol", "one"),
                    timeline_commit("bbbbbbb", "SUCCESS"),
                ],
                None,
            ),
        );
        // 切換前先把 cache 熱好：冷 cache 一定會無條件重建，不管
        // `expand_commits` 有沒有被 cache key 追蹤，這種情況下就算追蹤機制
        // 壞了，這個測試也照樣會過。
        render_to_string(&mut view);

        view.toggle_commit_log();
        let screen = render_to_string(&mut view);

        assert!(!screen.contains("aaaaaaa"), "got:\n{screen}");
        assert!(!screen.contains("bbbbbbb"), "got:\n{screen}");
        assert!(screen.contains("2 個 commit"), "got:\n{screen}");
        // 中間夾的留言必須在收合後存活——只有 commit 會被折疊。
        assert!(screen.contains("one"), "got:\n{screen}");
    }

    #[test]
    fn toggle_commit_log_has_no_effect_on_issues_tab() {
        let mut view = view_with_issue("issue body".to_string());
        assert!(view.expand_commits);

        view.handle_preview_event(UserEvent::ToggleCommitLog, 1);
        assert!(view.expand_commits, "Issues tab must ignore the toggle");

        view.handle_list_event(UserEvent::ToggleCommitLog, 1);
        assert!(view.expand_commits, "Issues tab must ignore the toggle");

        assert!(
            !view
                .status_hints()
                .iter()
                .any(|(events, _)| events.contains(&UserEvent::ToggleCommitLog)),
            "no hint should be offered for a key that does nothing here"
        );
    }

    #[test]
    fn toggle_commit_log_flips_expand_commits_on_pr_tab() {
        let mut view = view_with_body("body".to_string());
        assert!(view.expand_commits);

        view.handle_preview_event(UserEvent::ToggleCommitLog, 1);
        assert!(!view.expand_commits);

        view.handle_list_event(UserEvent::ToggleCommitLog, 1);
        assert!(view.expand_commits);
    }

    /// 跟 `view_with_body` 共用同一個 PR fixture，只覆寫這個測試在乎的
    /// 兩個欄位——避免整段複製 `GhPullRequest` 建構，`GhPullRequest` 之後
    /// 加欄位時只有一處要跟著改。
    fn view_with_pr_labels(
        labels: Vec<crate::github::GhLabel>,
        title: &str,
    ) -> GitHubView<'static> {
        let mut view = view_with_body(String::new());
        view.pull_requests[0].labels = labels;
        view.pull_requests[0].title = title.to_string();
        view
    }

    /// #214：窄版提示列第一組固定是 `?` 開說明；寬版不佔位；打字中不提示。
    #[test]
    fn narrow_hints_start_with_help_except_while_typing() {
        let mut view = view_with_body("body".to_string());
        view.focus = GitHubFocus::List;
        let first = |v: &GitHubView<'_>| v.status_hints().first().map(|(e, _)| e.to_vec());

        render_to_string_at_width(&mut view, 40);
        assert_eq!(first(&view), Some(vec![UserEvent::HelpToggle]));

        view.focus = GitHubFocus::Prompt;
        assert_ne!(first(&view), Some(vec![UserEvent::HelpToggle]));

        view.focus = GitHubFocus::List;
        render_to_string_at_width(&mut view, 100);
        assert_ne!(first(&view), Some(vec![UserEvent::HelpToggle]));
    }

    /// #214：40 欄（手機）時單欄顯示，清單列沒有狀態欄、標題有位置，
    /// 四個分頁的短標籤都看得到；focus 切到 preview 才改畫 preview。
    #[test]
    fn narrow_width_shows_single_pane_with_short_tabs() {
        let title = "Narrow title here";
        let mut view = view_with_pr_labels(vec![], title);
        view.active_tab = GitHubTab::PullRequests;

        let list = render_to_string_at_width(&mut view, 40);
        assert!(view.is_narrow());
        for tab in ["[1]I", "[2]P", "[3]B", "[4]CI"] {
            assert!(list.contains(tab), "tab {tab} missing:\n{list}");
        }
        assert!(list.contains(title), "title must fit in list:\n{list}");
        assert!(
            !list.contains("開啟"),
            "state column must be dropped:\n{list}"
        );
        // 單欄時清單吃滿全寬：邊框在最右欄，而不是 40% 處
        assert!(
            list.lines()
                .skip(3)
                .all(|l| !l.trim_end_matches(['"', ' ']).contains("│ ")),
            "list must span the full width:\n{list}"
        );

        view.focus = GitHubFocus::Preview;
        let preview = render_to_string_at_width(&mut view, 40);
        assert!(
            preview.contains("內文"),
            "preview must be shown:\n{preview}"
        );
        assert!(!preview.contains('▸'), "list must be hidden:\n{preview}");
    }

    /// #214：flash 訊息比畫面寬時截成 `…`，不會被切掉半個字。
    #[test]
    fn narrow_flash_message_is_truncated() {
        let mut view = view_with_pr_labels(vec![], "t");
        view.flash_message = Some(("x".repeat(80), false));
        let screen = render_to_string_at_width(&mut view, 40);
        // 分頁、提示列也可能出現 `…`，所以要連同被截斷的內容一起比對
        assert!(screen.contains(&format!("{}…", "x".repeat(20))), "{screen}");
    }

    /// 60 欄以上維持原本的左右分割。
    #[test]
    fn width_60_keeps_split_layout() {
        let mut view = view_with_pr_labels(vec![], "Wide title");
        view.active_tab = GitHubTab::PullRequests;
        let screen = render_to_string_at_width(&mut view, 60);
        assert!(!view.is_narrow());
        assert!(screen.contains("[2]PRs"), "full tab labels:\n{screen}");
        assert!(screen.contains('│'), "split layout kept:\n{screen}");
    }

    /// #112：labels 一多就把標題擠到看不見。色塊模式（`t`）要顯示每個
    /// label 對應顏色的方塊、不顯示名稱，讓出來的欄寬要能讓標題露出更多。
    #[test]
    fn compact_label_mode_hides_names_and_frees_title_space() {
        let labels = vec![
            crate::github::GhLabel {
                name: "alpha".to_string(),
                color: Some("00ff00".to_string()),
            },
            crate::github::GhLabel {
                name: "beta".to_string(),
                color: Some("ff0000".to_string()),
            },
        ];
        let title = "This is a genuinely long pull request title that needs room";
        let mut view = view_with_pr_labels(labels, title);
        assert_eq!(view.label_mode, LabelMode::Swatches, "預設是色塊");
        view.toggle_label_mode();
        assert_eq!(view.label_mode, LabelMode::Names);

        // preview（`│` 右側）一律顯示完整 label 名稱與標題，不受這個設定
        // 影響——斷言只看 list 那一欄（`│` 左側），才是真正在測的東西。
        let list_row = |screen: &str| -> String {
            screen
                .lines()
                .find(|l| l.contains("#1"))
                .unwrap_or_else(|| panic!("找不到列表列：\n{screen}"))
                .split('│')
                .next()
                .unwrap()
                .to_string()
        };

        let names_screen = render_to_string_at_width(&mut view, 100);
        let names_row = list_row(&names_screen);
        assert!(
            names_row.contains("alpha") && names_row.contains("beta"),
            "names mode must show label text in the list row:\n{names_row}"
        );
        assert!(
            !names_row.contains('▮'),
            "names mode must not draw swatches:\n{names_row}"
        );

        view.toggle_label_mode();
        assert_eq!(view.label_mode, LabelMode::Swatches);
        let swatch_screen = render_to_string_at_width(&mut view, 100);
        let swatch_row = list_row(&swatch_screen);
        assert!(
            !swatch_row.contains("alpha") && !swatch_row.contains("beta"),
            "swatch mode must hide label text in the list row:\n{swatch_row}"
        );
        assert!(
            swatch_row.contains("▮▮"),
            "swatch mode must draw one block per label, tight-packed:\n{swatch_row}"
        );

        // 色塊比 "[alpha, beta]" 短很多，讓出來的欄寬應該讓標題露出更多字。
        let title_prefix = &title[..7];
        assert!(
            !names_row.contains(title_prefix),
            "names mode is the regression case: title should still be cut off in the list row:\n{names_row}"
        );
        assert!(
            swatch_row.contains(title_prefix),
            "swatch mode should free up enough width to show more of the title in the list row:\n{swatch_row}"
        );
    }

    /// `t` 在 Issues／PRs 兩個分頁都要生效——不像 `z`（commit log）只對 PR
    /// 有意義，labels 精簡顯示兩個分頁都有需求。
    #[test]
    fn label_compact_toggle_flips_on_both_tabs_and_both_foci() {
        let mut pr_view = view_with_body("body".to_string());
        assert_eq!(pr_view.label_mode, LabelMode::Swatches);
        pr_view.handle_list_event(UserEvent::ToggleLabelMode, 1);
        assert_eq!(pr_view.label_mode, LabelMode::Names);
        pr_view.handle_preview_event(UserEvent::ToggleLabelMode, 1);
        assert_eq!(pr_view.label_mode, LabelMode::Swatches);

        let mut issue_view = view_with_issue("issue body".to_string());
        assert_eq!(issue_view.label_mode, LabelMode::Swatches);
        issue_view.handle_list_event(UserEvent::ToggleLabelMode, 1);
        assert_eq!(issue_view.label_mode, LabelMode::Names);
        issue_view.handle_preview_event(UserEvent::ToggleLabelMode, 1);
        assert_eq!(issue_view.label_mode, LabelMode::Swatches);
    }

    fn press_key(view: &mut GitHubView<'_>, key: ratatui::crossterm::event::KeyEvent) {
        view.handle_event(UserEventWithCount::from_event(UserEvent::Unknown), key);
    }

    #[test]
    fn digit_keys_jump_to_tab_in_list_focus() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = view_with_body("body".to_string());
        for (c, tab) in [
            ('3', GitHubTab::Branches),
            ('4', GitHubTab::Ci),
            ('1', GitHubTab::Issues),
            ('2', GitHubTab::PullRequests),
        ] {
            press_key(&mut view, KeyEvent::from(KeyCode::Char(c)));
            assert_eq!(view.active_tab, tab, "key {c}");
        }
    }

    #[test]
    fn unmapped_and_modified_digits_do_not_switch_tab() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let mut view = view_with_body("body".to_string());
        for key in [
            KeyEvent::from(KeyCode::Char('5')),
            KeyEvent::new(KeyCode::Char('0'), KeyModifiers::ALT),
            KeyEvent::new(KeyCode::Char('3'), KeyModifiers::ALT),
        ] {
            press_key(&mut view, key);
            assert_eq!(view.active_tab, GitHubTab::PullRequests, "{key:?}");
        }
    }

    #[test]
    fn zero_key_goes_to_bottom_in_preview() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = view_with_body("body".to_string());
        let zero = KeyEvent::from(KeyCode::Char('0'));
        view.focus = GitHubFocus::Preview;
        view.preview_height = 10;

        view.last_preview_len = 50;
        press_key(&mut view, zero);
        assert_eq!(view.preview_offset, 40);

        // 內容比視窗短：不能往下捲
        view.last_preview_len = 5;
        press_key(&mut view, zero);
        assert_eq!(view.preview_offset, 0);
    }

    #[test]
    fn zero_key_goes_to_bottom_in_list() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = many_branches_view(20);
        view.selected_index = 0;
        view.preview_offset = 3;
        press_key(&mut view, KeyEvent::from(KeyCode::Char('0')));
        assert_eq!(view.selected_index, 19);
        assert_eq!(view.preview_offset, 0);
        assert_eq!(view.active_tab, GitHubTab::Branches);
    }

    #[test]
    fn digit_for_current_tab_keeps_scroll_state() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = view_with_body("body".to_string());
        view.preview_offset = 3;
        press_key(&mut view, KeyEvent::from(KeyCode::Char('2')));
        assert_eq!(view.preview_offset, 3);
    }

    #[test]
    fn digit_in_prompt_focus_goes_to_search_input() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = view_with_body("body".to_string());
        view.focus = GitHubFocus::Prompt;
        press_key(&mut view, KeyEvent::from(KeyCode::Char('4')));
        assert_eq!(view.active_tab, GitHubTab::PullRequests);
        assert_eq!(view.search_input.value(), "4");
    }

    /// 搜尋 prompt 裡打字母 `t`：要進 search_input，不能被攔截去切換
    /// label 顯示模式——這是重用既有事件最容易踩的雷，`event.rs::handle_prompt_event`
    /// 的 fallback 分支理論上會處理對，這裡直接鎖住行為。
    #[test]
    fn typing_t_in_prompt_focus_reaches_search_input_not_label_toggle() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let mut view = view_with_body("body".to_string());
        view.focus = GitHubFocus::Prompt;
        assert_eq!(view.label_mode, LabelMode::Swatches);

        view.handle_event(
            UserEventWithCount::new(UserEvent::ToggleLabelMode, 1),
            KeyEvent::from(KeyCode::Char('t')),
        );

        assert_eq!(
            view.label_mode,
            LabelMode::Swatches,
            "typing inside the search prompt must not toggle label mode"
        );
        assert_eq!(view.search_input.value(), "t");
    }

    /// 色塊模式的提示只在使用者真的切換過去時才出現，平常（預設的名稱
    /// 模式）不佔狀態列空間。
    #[test]
    fn label_mode_hint_only_shown_in_swatch_mode() {
        let mut view = view_with_body("body".to_string());
        view.focus = GitHubFocus::List;

        let has_hint = |view: &GitHubView<'_>| {
            view.status_hints()
                .iter()
                .any(|(events, _)| events.contains(&UserEvent::ToggleLabelMode))
        };

        assert!(has_hint(&view), "swatch mode (default) must show the hint");
        view.toggle_label_mode();
        assert!(!has_hint(&view), "names mode must not show the hint");
    }

    /// `r` 在 List 跟 Preview 兩個 focus 都要能觸發同一個刷新動作——
    /// Preview 之前完全沒有接 `UserEvent::Refresh`，在 gh 的 detail
    /// （PR/Issue 詳情，含留言）裡按 r 沒有任何反應。
    #[test]
    fn refresh_triggers_from_both_list_and_preview_focus() {
        let (mut view, rx) = view_with_body_and_rx("body".to_string());

        view.handle_preview_event(UserEvent::Refresh, 1);
        assert!(matches!(view.load_state, LoadState::Loading));
        let sent = rx.try_recv();
        assert!(
            matches!(sent, Ok(AppEvent::RefreshGitHub { .. })),
            "preview focus must send RefreshGitHub, got: {sent:?}"
        );

        view.load_state = LoadState::Idle;
        view.handle_list_event(UserEvent::Refresh, 1);
        assert!(matches!(view.load_state, LoadState::Loading));
        let sent = rx.try_recv();
        assert!(
            matches!(sent, Ok(AppEvent::RefreshGitHub { .. })),
            "list focus must keep sending RefreshGitHub, got: {sent:?}"
        );
    }

    /// Preview 的狀態列必須把 `refresh` 提示出來，使用者才知道 r 在這裡
    /// 有作用，不用去猜或翻說明頁。
    #[test]
    fn preview_status_hints_include_refresh() {
        let mut view = view_with_body("body".to_string());
        view.focus = GitHubFocus::Preview;
        assert!(
            view.status_hints()
                .iter()
                .any(|(events, _)| events.contains(&UserEvent::Refresh)),
            "got: {:?}",
            view.status_hints()
        );
    }

    // ── timeline debounce ──

    fn debounce_issue(number: u64, title: &str) -> GhIssue {
        GhIssue {
            number,
            title: title.to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: "alice".to_string(),
            },
            created_at: String::new(),
            body: String::new(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            parent: None,
            sub_issues: Vec::new(),
        }
    }

    /// 三個 issue（#1 alpha、#2 beta、#3 gamma），選取在第一筆。
    fn debounce_view() -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let (tx, rx) = Sender::channel_for_test();
        let data = GitHubData {
            issues: vec![
                debounce_issue(1, "alpha"),
                debounce_issue(2, "beta"),
                debounce_issue(3, "gamma"),
            ],
            ..Default::default()
        };
        let view = GitHubView::new(View::Default, data, tx);
        (view, rx)
    }

    fn timeline_requests(rx: &std::sync::mpsc::Receiver<AppEvent>) -> Vec<u64> {
        rx.try_iter()
            .filter_map(|e| match e {
                AppEvent::LoadGitHubTimeline { number, .. } => Some(number),
                _ => None,
            })
            .collect()
    }

    fn press(view: &mut GitHubView<'_>, event: UserEvent) {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        view.handle_event(
            UserEventWithCount::new(event, 1),
            KeyEvent::from(KeyCode::Null),
        );
    }

    #[test]
    fn on_tick_sends_timeline_request_only_at_the_debounce_boundary() {
        let (mut view, rx) = debounce_view();
        let t0 = Instant::now();
        view.schedule_timeline_for_selected(t0);

        view.on_tick(t0 + TIMELINE_DEBOUNCE - Duration::from_millis(1));
        assert!(timeline_requests(&rx).is_empty());

        view.on_tick(t0 + TIMELINE_DEBOUNCE);
        assert_eq!(timeline_requests(&rx), vec![1]);

        // 送出後排程已清掉，之後的 tick 不會再送
        view.on_tick(t0 + TIMELINE_DEBOUNCE * 2);
        assert!(timeline_requests(&rx).is_empty());
    }

    #[test]
    fn rapid_selection_changes_send_one_request_for_the_last_item() {
        let (mut view, rx) = debounce_view();
        let t0 = Instant::now();

        press(&mut view, UserEvent::NavigateDown);
        press(&mut view, UserEvent::NavigateDown);

        view.on_tick(t0 + Duration::from_millis(100));
        assert!(timeline_requests(&rx).is_empty(), "debounce 期間不該送");

        view.on_tick(Instant::now() + TIMELINE_DEBOUNCE);
        assert_eq!(timeline_requests(&rx), vec![3]);
    }

    #[test]
    fn debounced_tick_skips_items_whose_timeline_is_already_requested() {
        let (mut view, rx) = debounce_view();
        view.timeline
            .entry((GhItemKind::Issue, 1))
            .or_default()
            .state = TimelineLoad::Loaded;

        let t0 = Instant::now();
        view.schedule_timeline_for_selected(t0);
        view.on_tick(t0 + TIMELINE_DEBOUNCE);

        assert!(timeline_requests(&rx).is_empty());
    }

    /// 搜尋打字讓選到的項目換了、index 卻仍是 0——舊的 `(tab, index)`
    /// 比對會漏掉，preview 就卡在 loading。
    #[test]
    fn typing_in_search_requests_timeline_for_the_newly_selected_item() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};

        let (mut view, rx) = debounce_view();
        view.focus = GitHubFocus::Prompt;

        view.handle_event(
            UserEventWithCount::new(UserEvent::Unknown, 1),
            KeyEvent::from(KeyCode::Char('g')),
        );
        assert_eq!(
            view.selected_number_and_kind(),
            Some((3, GhItemKind::Issue))
        );

        view.on_tick(Instant::now() + TIMELINE_DEBOUNCE);
        assert_eq!(timeline_requests(&rx), vec![3]);
    }

    /// 帶快取資料重開 view（`open_github` → `new`）時，初始選取項目的
    /// timeline 要在第一個 Tick 補送，不能卡在 loading 等使用者移動選取。
    #[test]
    fn reopen_with_cached_data_requests_timeline_on_first_tick() {
        let (mut view, rx) = debounce_view();
        assert!(timeline_requests(&rx).is_empty());

        view.on_tick(Instant::now());

        assert_eq!(timeline_requests(&rx), vec![1]);
    }

    #[test]
    fn jump_to_issue_requests_timeline() {
        let (mut view, rx) = debounce_view();

        assert!(view.jump_to_issue(2));

        assert_eq!(timeline_requests(&rx), vec![2]);
    }

    /// `update_data` 已立即送出首頁請求，之後到期的 debounce tick 不能再送第二次。
    #[test]
    fn expired_tick_after_immediate_request_does_not_duplicate() {
        let (mut view, rx) = debounce_view();
        let t0 = Instant::now();
        view.schedule_timeline_for_selected(t0);

        view.update_data(vec![debounce_issue(9, "new")], Vec::new(), None, None);
        assert_eq!(timeline_requests(&rx), vec![9]);

        view.on_tick(t0 + TIMELINE_DEBOUNCE);
        assert!(timeline_requests(&rx).is_empty());
    }

    // ── Branches 分頁 ──

    fn test_branch(name: &str, additions: u32, deletions: u32) -> GhBranch {
        GhBranch {
            name: name.to_string(),
            head_oid: "0123456789abcdef".to_string(),
            committer_date: "2026-01-02".to_string(),
            author: "alice".to_string(),
            diff_stat: Some(DiffStat {
                additions,
                deletions,
            }),
            url: format!("https://example.com/compare/{name}?expand=1"),
        }
    }

    fn branches_view() -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let (tx, rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, GitHubData::default(), tx);
        view.active_tab = GitHubTab::Branches;
        (view, rx)
    }

    #[test]
    fn tab_key_cycles_issues_prs_branches_ci_and_back() {
        let (mut view, _rx) = branches_view();
        view.active_tab = GitHubTab::Issues;

        let mut seen = Vec::new();
        for _ in 0..4 {
            view.handle_list_event(UserEvent::RefList, 1);
            seen.push(view.active_tab);
        }

        assert_eq!(
            seen,
            [
                GitHubTab::PullRequests,
                GitHubTab::Branches,
                GitHubTab::Ci,
                GitHubTab::Issues
            ]
        );
    }

    /// `f` 在 gh view 的三個分頁都是 fetch：Branches 的行數靠本機 commit，要能就地補抓。
    #[test]
    fn fetch_key_requests_fetch_on_every_tab() {
        for tab in [
            GitHubTab::Issues,
            GitHubTab::PullRequests,
            GitHubTab::Branches,
        ] {
            let (mut view, rx) = branches_view();
            view.active_tab = tab;

            view.handle_list_event(UserEvent::Fetch, 1);

            assert!(matches!(rx.try_recv(), Ok(AppEvent::FetchAll)), "{tab:?}");
        }
    }

    #[test]
    fn tab_prev_is_inverse_of_next() {
        for tab in [
            GitHubTab::Issues,
            GitHubTab::PullRequests,
            GitHubTab::Branches,
            GitHubTab::Ci,
        ] {
            assert_eq!(tab.next().prev(), tab);
            assert_eq!(tab.prev().next(), tab);
        }
    }

    #[test]
    fn ref_list_prev_cycles_tabs_backwards() {
        let (mut view, _rx) = branches_view();
        view.active_tab = GitHubTab::Issues;

        for expected in [
            GitHubTab::Ci,
            GitHubTab::Branches,
            GitHubTab::PullRequests,
            GitHubTab::Issues,
        ] {
            view.handle_list_event(UserEvent::RefListPrev, 1);
            assert_eq!(view.active_tab, expected);
        }
    }

    #[test]
    fn branches_are_preloaded_with_the_view_and_only_retried_after_failure() {
        let (mut view, rx) = branches_view();
        view.active_tab = GitHubTab::PullRequests;

        // 開 view 時 `App::open_github` 已送出載入，view 從 Loading 起跳：
        // 切進分頁與載入中按 r 都不重複送
        assert!(matches!(view.branches_load, LoadState::Loading));
        view.handle_list_event(UserEvent::RefList, 1);
        assert_eq!(view.active_tab, GitHubTab::Branches);
        assert!(rx.try_recv().is_err());
        view.handle_list_event(UserEvent::Refresh, 1);
        assert!(rx.try_recv().is_err());

        // 預載失敗：沒有舊資料 → 錯誤頁；再切進來會重試
        view.set_branches(Err("boom".to_string()));
        assert!(matches!(view.branches_load, LoadState::Error(_)));
        view.active_tab = GitHubTab::PullRequests;
        view.handle_list_event(UserEvent::RefList, 1);
        assert!(matches!(rx.try_recv(), Ok(AppEvent::LoadGitHubBranches)));

        // 成功後切走再切回來不重抓
        view.set_branches(Ok((vec![test_branch("a", 1, 1)], false)));
        view.active_tab = GitHubTab::PullRequests;
        view.handle_list_event(UserEvent::RefList, 1);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn failed_reload_keeps_old_branches_and_flashes() {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("a", 1, 1)], false)));

        view.set_branches(Err("offline".to_string()));

        assert_eq!(view.branches.len(), 1);
        assert!(matches!(view.branches_load, LoadState::Idle));
        assert_eq!(view.flash_message, Some(("offline".to_string(), true)));
    }

    #[test]
    fn branches_render_as_cards_with_line_stat() {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((
            vec![test_branch("feat/a", 12, 3), test_branch("fix/b", 700, 0)],
            false,
        )));

        let screen = render_to_string(&mut view);

        assert!(screen.contains("Branches (2)"), "got:\n{screen}");
        assert!(screen.contains("feat/a"), "got:\n{screen}");
        assert!(screen.contains("+12 -3 =15"), "got:\n{screen}");
        assert!(screen.contains("fix/b"), "got:\n{screen}");
        assert!(screen.contains("+700 -0 =700"), "got:\n{screen}");
    }

    #[test]
    fn truncated_branches_show_the_limit_footer() {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("a", 1, 1)], true)));

        let screen = render_to_string(&mut view);

        assert!(
            screen.contains(&crate::github::BRANCH_LIMIT.to_string()),
            "got:\n{screen}"
        );
    }

    #[test]
    fn selection_scrolls_by_whole_cards() {
        let (mut view, _rx) = branches_view();
        let many = (0..10)
            .map(|i| test_branch(&format!("b{i}"), i, 0))
            .collect();
        view.set_branches(Ok((many, false)));
        render_to_string(&mut view); // 填入 height

        for _ in 0..9 {
            view.handle_list_event(UserEvent::NavigateDown, 1);
        }
        let screen = render_to_string(&mut view);

        assert_eq!(view.selected_index, 9);
        assert!(view.offset > 0);
        assert!(screen.contains("b9"), "got:\n{screen}");
        assert!(!screen.contains(" b0 "), "got:\n{screen}");
    }

    /// 作者篩選獨立於搜尋字串：數字 jump 清掉搜尋後，切回 Branches 仍要套用作者篩選。
    #[test]
    fn numeric_jump_keeps_the_branch_author_filter() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let (mut view, _rx) = branches_view();
        let mut other = test_branch("b", 1, 1);
        other.author = "bob".to_string();
        view.set_branches(Ok((vec![test_branch("a", 1, 1), other], false)));
        view.cycle_author();
        assert_eq!(view.current_list_len(), 1);

        view.active_tab = GitHubTab::Issues;
        view.focus = GitHubFocus::Prompt;
        view.search_input = "5".into();
        view.handle_prompt_event(UserEvent::Confirm, 1, KeyEvent::from(KeyCode::Enter));
        view.active_tab = GitHubTab::Branches;

        assert_eq!(view.current_list_len(), 1);
    }

    #[test]
    fn search_filters_branches_and_selection_follows_the_filter() {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((
            vec![test_branch("feat/a", 1, 1), test_branch("fix/b", 2, 2)],
            false,
        )));

        view.search_input = "fix".into();
        view.rebuild_filtered_indices();

        assert_eq!(view.current_list_len(), 1);
        assert_eq!(view.actual_index(0), 1);
        assert_eq!(
            view.selected_url().as_deref(),
            Some("https://example.com/compare/fix/b?expand=1")
        );
    }

    #[test]
    fn numeric_query_on_branches_is_a_filter_not_a_jump() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("release-2026", 1, 1)], false)));
        view.focus = GitHubFocus::Prompt;
        view.search_input = "2026".into();
        view.rebuild_filtered_indices();

        view.handle_prompt_event(
            UserEvent::Confirm,
            1,
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        );

        assert_eq!(view.focus, GitHubFocus::List);
        assert_eq!(view.search_input.value(), "2026");
        assert_eq!(view.current_list_len(), 1);
    }

    #[test]
    fn pr_only_actions_are_inert_on_branches() {
        let (mut view, rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("a", 1, 1)], false)));

        for event in [
            UserEvent::Confirm,
            UserEvent::DetailPaneToggle,
            UserEvent::MergePr,
            UserEvent::ToggleIssueState,
            UserEvent::TogglePrDraft,
        ] {
            view.handle_list_event(event, 1);
        }

        assert_eq!(view.focus, GitHubFocus::List, "no preview for branches");
        assert!(rx.try_recv().is_err(), "no event should be sent");
    }

    #[test]
    fn branches_copy_url_open_and_name() {
        let (mut view, rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("feat/a", 1, 1)], false)));

        view.handle_list_event(UserEvent::ShortCopy, 1);
        let AppEvent::CopyToClipboard { value, .. } = rx.try_recv().unwrap() else {
            panic!("expected CopyToClipboard");
        };
        assert_eq!(value, "https://example.com/compare/feat/a?expand=1");

        view.handle_list_event(UserEvent::FullCopy, 1);
        assert!(matches!(rx.try_recv(), Ok(AppEvent::OpenUrl(_))));

        view.handle_list_event(UserEvent::TagCopy, 1);
        let AppEvent::CopyToClipboard { value, .. } = rx.try_recv().unwrap() else {
            panic!("expected CopyToClipboard");
        };
        assert_eq!(value, "feat/a");
    }

    #[test]
    fn branches_status_hints_offer_only_working_keys() {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((vec![test_branch("a", 1, 1)], false)));

        let events: Vec<_> = view
            .status_hints()
            .into_iter()
            .flat_map(|(events, _)| events.to_vec())
            .collect();

        for useless in [
            UserEvent::Confirm,
            UserEvent::DetailPaneToggle,
            UserEvent::MergePr,
        ] {
            assert!(!events.contains(&useless), "{useless:?} does nothing here");
        }
        assert!(events.contains(&UserEvent::RefList));
        // `"` 在這個分頁是作者篩選
        assert!(events.contains(&UserEvent::AuthorFilter));
    }

    fn author_branch(name: &str, author: &str) -> GhBranch {
        GhBranch {
            author: author.to_string(),
            ..test_branch(name, 1, 1)
        }
    }

    fn three_authors_view() -> GitHubView<'static> {
        let (mut view, _rx) = branches_view();
        view.set_branches(Ok((
            vec![
                author_branch("a1", "alice"),
                author_branch("b1", "bob"),
                author_branch("a2", "alice"),
                author_branch("c1", "carol"),
            ],
            false,
        )));
        view
    }

    #[test]
    fn filter_key_cycles_authors_then_back_to_all() {
        let mut view = three_authors_view();
        let mut seen = Vec::new();
        for _ in 0..4 {
            view.handle_list_event(UserEvent::Filter, 1);
            seen.push((view.branches_author.clone(), view.current_list_len()));
        }

        // 依最近 commit 的出現順序：alice(2) → bob(1) → carol(1) → 所有作者(4)
        assert_eq!(
            seen,
            [
                (Some("alice".to_string()), 2),
                (Some("bob".to_string()), 1),
                (Some("carol".to_string()), 1),
                (None, 4),
            ]
        );
    }

    #[test]
    fn author_filter_combines_with_search_and_survives_clearing_it() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let mut view = three_authors_view();
        view.handle_list_event(UserEvent::Filter, 1); // alice
        view.search_input = "a2".into();
        view.rebuild_filtered_indices();
        assert_eq!(view.current_list_len(), 1);
        assert_eq!(view.actual_index(0), 2);

        // 清掉搜尋字串後作者篩選仍在
        view.focus = GitHubFocus::Prompt;
        view.handle_prompt_event(
            UserEvent::Cancel,
            1,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        );
        assert_eq!(view.branches_author.as_deref(), Some("alice"));
        assert_eq!(view.current_list_len(), 2);
    }

    #[test]
    fn author_filter_is_dropped_when_that_author_disappears_after_reload() {
        let mut view = three_authors_view();
        view.handle_list_event(UserEvent::Filter, 1); // alice
        view.handle_list_event(UserEvent::Filter, 1); // bob

        view.set_branches(Ok((vec![author_branch("a1", "alice")], false)));

        assert_eq!(view.branches_author, None);
        assert_eq!(view.current_list_len(), 1);
    }

    #[test]
    fn header_shows_the_selected_author() {
        let mut view = three_authors_view();
        // 四個 tab 標籤加起來已逼近 60 欄，篩選標籤會被切掉，換寬一點的畫面
        assert!(render_to_string_at_width(&mut view, 80).contains("[所有作者]"));

        view.handle_list_event(UserEvent::Filter, 1);

        assert!(render_to_string_at_width(&mut view, 80).contains("[@alice]"));
    }

    fn many_branches_view(n: usize) -> GitHubView<'static> {
        let (mut view, _rx) = branches_view();
        let items = (0..n)
            .map(|i| test_branch(&format!("b{i:02}"), i as u32, 0))
            .collect();
        view.set_branches(Ok((items, false)));
        view
    }

    #[test]
    fn wide_terminal_packs_several_cards_per_row() {
        let mut view = many_branches_view(6);

        let screen = render_to_string_at_width(&mut view, 120);

        assert_eq!(view.branch_columns(), 3);
        // 同一個畫面列上並排出現三張卡片的標題
        let title_row = screen
            .lines()
            .find(|l| l.contains("b00"))
            .expect("first card title");
        assert!(
            title_row.contains("b01") && title_row.contains("b02"),
            "got:\n{screen}"
        );
        assert!(!title_row.contains("b03"), "got:\n{screen}");
    }

    #[test]
    fn narrow_terminal_falls_back_to_one_card_per_row() {
        let mut view = many_branches_view(3);

        let screen = render_to_string_at_width(&mut view, 30);

        assert_eq!(view.branch_columns(), 1);
        let title_row = screen.lines().find(|l| l.contains("b00")).unwrap();
        assert!(!title_row.contains("b01"), "got:\n{screen}");
    }

    #[test]
    fn up_down_move_a_whole_row_and_left_right_move_one_card() {
        let mut view = many_branches_view(8);
        render_to_string_at_width(&mut view, 120); // cols = 3

        view.handle_list_event(UserEvent::NavigateDown, 1);
        assert_eq!(view.selected_index, 3);
        view.handle_list_event(UserEvent::NavigateRight, 1);
        assert_eq!(view.selected_index, 4);
        view.handle_list_event(UserEvent::NavigateLeft, 2);
        assert_eq!(view.selected_index, 2);
        view.handle_list_event(UserEvent::NavigateUp, 1);
        assert_eq!(view.selected_index, 0);

        // 最後一列不滿時往下停在最後一張，不越界
        view.selected_index = 4;
        view.handle_list_event(UserEvent::NavigateDown, 1);
        assert_eq!(view.selected_index, 7);
        assert_eq!(
            view.focus,
            GitHubFocus::List,
            "左右鍵不能關掉或進入 preview"
        );
    }

    #[test]
    fn grid_scroll_keeps_selected_row_visible_and_offset_row_aligned() {
        let mut view = many_branches_view(30);
        render_to_string_at_width(&mut view, 120); // cols = 3

        for _ in 0..9 {
            view.handle_list_event(UserEvent::NavigateDown, 1);
        }
        let screen = render_to_string_at_width(&mut view, 120);

        assert_eq!(view.selected_index, 27);
        assert_eq!(view.offset % 3, 0);
        assert!(screen.contains("b27"), "got:\n{screen}");
        assert!(!screen.contains("b00"), "got:\n{screen}");
    }

    // ── CI 分頁 ──

    fn ci_entry(number: u64, checks: &[(crate::github::CheckState, Option<u64>)]) -> CiEntry {
        CiEntry {
            number,
            title: format!("pr{number}"),
            url: format!("https://x/pull/{number}"),
            branch: format!("b{number}"),
            head_sha: "sha".to_string(),
            checks: checks
                .iter()
                .enumerate()
                .map(|(i, &(state, run_id))| crate::github::GhCheck {
                    name: format!("c{i}"),
                    state,
                    run_id,
                })
                .collect(),
        }
    }

    fn ci_view() -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let (tx, rx) = Sender::channel_for_test();
        let mut view = GitHubView::new(View::Default, GitHubData::default(), tx)
            .with_ci_interval(Duration::from_secs(15));
        view.active_tab = GitHubTab::Ci;
        (view, rx)
    }

    fn ci_load_requests(rx: &std::sync::mpsc::Receiver<AppEvent>) -> Vec<u64> {
        rx.try_iter()
            .filter_map(|e| match e {
                AppEvent::LoadGitHubCi { generation } => Some(generation),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ci_tick_sends_only_on_ci_tab_when_due_and_idle() {
        let (mut view, rx) = ci_view();
        let t0 = Instant::now();

        // 還沒排過（ci_due 為 None）
        view.on_tick(t0);
        assert!(ci_load_requests(&rx).is_empty());

        // due 未到
        view.ci_due = Some(t0 + Duration::from_secs(5));
        view.on_tick(t0);
        assert!(ci_load_requests(&rx).is_empty());

        // 非 CI 分頁
        view.active_tab = GitHubTab::Branches;
        view.on_tick(t0 + Duration::from_secs(5));
        assert!(ci_load_requests(&rx).is_empty());

        // in-flight
        view.active_tab = GitHubTab::Ci;
        view.ci_in_flight = true;
        view.on_tick(t0 + Duration::from_secs(5));
        assert!(ci_load_requests(&rx).is_empty());

        // 到期、閒置：送出並標記 in-flight；同一輪不重送
        view.ci_in_flight = false;
        view.on_tick(t0 + Duration::from_secs(5));
        assert_eq!(ci_load_requests(&rx), vec![0]);
        view.on_tick(t0 + Duration::from_secs(6));
        assert!(ci_load_requests(&rx).is_empty());
    }

    /// 全綠的 PR 也要輪詢：要發現新 push、新 PR 與關閉的 PR。
    #[test]
    fn ci_tick_polls_even_when_everything_is_green() {
        use crate::github::CheckState::Passed;
        let (mut view, rx) = ci_view();
        let t0 = Instant::now();
        view.set_ci(0, Ok(vec![ci_entry(1, &[(Passed, Some(1))])]), t0);
        assert_eq!(view.ci_due, Some(t0 + Duration::from_secs(15)));

        view.on_tick(t0 + Duration::from_secs(15));

        assert_eq!(ci_load_requests(&rx), vec![0]);
    }

    #[test]
    fn entering_ci_tab_schedules_an_immediate_load() {
        let (mut view, rx) = ci_view();
        view.active_tab = GitHubTab::Branches;

        view.handle_list_event(UserEvent::RefList, 1);
        assert_eq!(view.active_tab, GitHubTab::Ci);
        view.on_tick(Instant::now());

        assert_eq!(ci_load_requests(&rx), vec![0]);
    }

    #[test]
    fn ci_stale_generation_is_dropped_and_reschedules_immediately() {
        use crate::github::CheckState::Passed;
        let (mut view, _rx) = ci_view();
        view.ci_in_flight = true;
        view.ci_generation = 2;
        let now = Instant::now();

        view.set_ci(1, Ok(vec![ci_entry(1, &[(Passed, None)])]), now);

        assert!(view.ci.is_empty());
        assert!(
            !view.ci_in_flight,
            "每個請求恰有一個回應，一定要清 in-flight"
        );
        assert_eq!(view.ci_due, Some(now));
    }

    /// 回應抵達時使用者已切到別的分頁：不能動到那個分頁的選取位置。
    #[test]
    fn ci_response_after_leaving_tab_keeps_other_tab_selection() {
        use crate::github::CheckState::Passed;
        let (mut view, _rx) = ci_view();
        view.active_tab = GitHubTab::Branches;
        view.selected_index = 5;

        view.set_ci(0, Ok(vec![ci_entry(1, &[(Passed, None)])]), Instant::now());

        assert_eq!(view.selected_index, 5);
        assert_eq!(view.ci.len(), 1);
    }

    #[test]
    fn ci_error_clears_in_flight_and_keeps_old_list() {
        use crate::github::CheckState::Passed;
        let (mut view, _rx) = ci_view();
        let now = Instant::now();
        view.set_ci(0, Ok(vec![ci_entry(1, &[(Passed, None)])]), now);
        view.ci_in_flight = true;

        view.set_ci(0, Err("boom".to_string()), now);

        assert!(!view.ci_in_flight);
        assert_eq!(view.ci.len(), 1);
        assert_eq!(view.flash_message, Some(("boom".to_string(), true)));
        assert_eq!(view.ci_due, Some(now + Duration::from_secs(15)));

        // 沒有舊資料時才整頁顯示錯誤
        let (mut empty, _rx) = ci_view();
        empty.set_ci(0, Err("boom".to_string()), now);
        assert!(matches!(empty.ci_load, LoadState::Error(_)));
    }

    #[test]
    fn ci_selection_follows_the_pr_number_after_reorder() {
        use crate::github::CheckState::{Failed, Passed};
        let (mut view, _rx) = ci_view();
        let now = Instant::now();
        view.set_ci(
            0,
            Ok(vec![
                ci_entry(1, &[(Passed, None)]),
                ci_entry(2, &[(Passed, None)]),
                ci_entry(3, &[(Passed, None)]),
            ]),
            now,
        );
        view.selected_index = 2; // #3

        // 重新載入後 #3 變成失敗，排到最前面
        view.set_ci(
            0,
            Ok(vec![
                ci_entry(3, &[(Failed, None)]),
                ci_entry(1, &[(Passed, None)]),
                ci_entry(2, &[(Passed, None)]),
            ]),
            now,
        );
        assert_eq!(view.selected_index, 0);

        // 選中的 PR 消失：夾在範圍內
        view.selected_index = 2;
        view.set_ci(0, Ok(vec![ci_entry(3, &[(Failed, None)])]), now);
        assert_eq!(view.selected_index, 0);
    }

    #[test]
    fn ci_rerun_success_invalidates_inflight_and_starts_observation() {
        use crate::github::CheckState::Pending;
        let (mut view, _rx) = ci_view();
        let now = Instant::now();

        view.on_ci_rerun_done(7, Ok(2), now);

        assert_eq!(view.ci_generation, 1);
        assert_eq!(view.ci_due, Some(now));
        let (_, observing) = view.ci_snapshot(now);
        assert_eq!(observing, vec![7]);
        let (_, observing) = view.ci_snapshot(now + CI_RERUN_OBSERVE + Duration::from_secs(1));
        assert!(observing.is_empty(), "觀察期過後就不再強制重抓");

        // 抓到 Pending 即解除
        view.on_ci_rerun_done(7, Ok(1), now);
        view.set_ci(2, Ok(vec![ci_entry(7, &[(Pending, Some(1))])]), now);
        assert!(view.ci_snapshot(now).1.is_empty());
    }

    #[test]
    fn ci_rerun_zero_runs_or_error_only_flashes() {
        let (mut view, _rx) = ci_view();
        let now = Instant::now();

        view.on_ci_rerun_done(7, Ok(0), now);
        assert!(matches!(view.flash_message, Some((_, true))));
        view.on_ci_rerun_done(7, Err("x".to_string()), now);

        assert_eq!(view.ci_generation, 0);
        assert!(view.ci_due.is_none());
    }

    #[test]
    fn ci_refresh_refetches_everything_without_cache() {
        use crate::github::CheckState::Passed;
        let (mut view, _rx) = ci_view();
        let now = Instant::now();
        view.set_ci(0, Ok(vec![ci_entry(1, &[(Passed, None)])]), now);

        view.handle_list_event(UserEvent::Refresh, 1);

        assert_eq!(view.ci_generation, 1);
        assert_eq!(view.ci.len(), 1, "畫面上的舊資料不先清掉");
        assert!(view.ci_snapshot(now).0.is_empty());
        assert_eq!(view.ci_snapshot(now).0.len(), 1, "只有一次整批重抓");
    }

    #[test]
    fn ci_rerun_key_opens_prompt_with_run_sets_or_flashes() {
        use crate::github::CheckState::{Failed, Passed, Pending};
        let (mut view, rx) = ci_view();
        let now = Instant::now();
        view.set_ci(
            0,
            Ok(vec![ci_entry(
                5,
                &[(Failed, Some(10)), (Passed, Some(10)), (Passed, Some(11))],
            )]),
            now,
        );

        view.handle_list_event(UserEvent::CiRerun, 1);
        assert!(matches!(
            rx.try_recv(),
            Ok(AppEvent::OpenCiRerunPrompt { number: 5, failed_runs, all_runs })
                if failed_runs == vec![10] && all_runs == vec![10, 11]
        ));

        // 進行中，或只有第三方 check：沒有可重跑的 run
        view.set_ci(
            0,
            Ok(vec![ci_entry(5, &[(Pending, Some(10)), (Failed, None)])]),
            now,
        );
        view.handle_list_event(UserEvent::CiRerun, 1);
        assert!(rx.try_recv().is_err());
        assert!(matches!(view.flash_message, Some((_, true))));
    }

    #[test]
    fn ci_enter_opens_checks_page_and_search_matches_title_and_branch() {
        use crate::github::CheckState::Passed;
        let (mut view, rx) = ci_view();
        let now = Instant::now();
        view.set_ci(
            0,
            Ok(vec![
                ci_entry(1, &[(Passed, None)]),
                ci_entry(2, &[(Passed, None)]),
            ]),
            now,
        );

        view.handle_list_event(UserEvent::Confirm, 1);
        assert!(matches!(
            rx.try_recv(),
            Ok(AppEvent::OpenUrl(url)) if url == "https://x/pull/1/checks"
        ));
        assert_eq!(view.focus, GitHubFocus::List);

        view.search_input = Input::new("b2".to_string());
        view.rebuild_filtered_indices();
        assert_eq!(view.current_list_len(), 1);
        assert_eq!(view.ci[view.actual_index(0)].number, 2);
    }

    #[test]
    fn ci_tab_renders_cards_and_header_counts_pending() {
        use crate::github::CheckState::{Failed, Passed, Pending};
        let (mut view, _rx) = ci_view();
        view.set_ci(
            0,
            Ok(vec![
                ci_entry(1, &[(Pending, Some(1))]),
                ci_entry(2, &[(Failed, Some(2)), (Passed, Some(2))]),
            ]),
            Instant::now(),
        );

        let screen = render_to_string_at_width(&mut view, 100);

        assert!(screen.contains("CI (1)"), "got:\n{screen}");
        assert!(screen.contains("#1 pr1"), "got:\n{screen}");
        assert!(screen.contains("b2 · 1/2"), "got:\n{screen}");
    }

    // ── 列表欄位排版、`"` 作者篩選（#227）──────────────────────────────

    fn pr_by(number: u64, author: &str, title: &str) -> GhPullRequest {
        GhPullRequest {
            number,
            title: title.to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: author.to_string(),
            },
            head_ref_name: "topic".to_string(),
            head_owner: None,
            head_ref_oid: "deadbeef".to_string(),
            base_ref_name: "main".to_string(),
            is_draft: false,
            head_branch_deletable: true,
            body: String::new(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            linked_issues: Vec::new(),
            diff_stat: crate::github::DiffStat::default(),
            ci: None,
        }
    }

    fn issue_by(number: u64, author: &str, title: &str) -> GhIssue {
        GhIssue {
            number,
            title: title.to_string(),
            state: "OPEN".to_string(),
            labels: Vec::new(),
            author: GhAuthor {
                login: author.to_string(),
            },
            created_at: String::new(),
            body: String::new(),
            url: String::new(),
            closed_at: None,
            updated_at: String::new(),
            parent: None,
            sub_issues: Vec::new(),
        }
    }

    fn view_with_items(
        issues: Vec<GhIssue>,
        prs: Vec<GhPullRequest>,
    ) -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let (tx, rx) = Sender::channel_for_test();
        let data = GitHubData {
            issues,
            pull_requests: prs,
            ..Default::default()
        };
        let mut view = GitHubView::new(View::Default, data, tx);
        view.active_tab = GitHubTab::PullRequests;
        view.focus = GitHubFocus::List;
        (view, rx)
    }

    fn three_prs() -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        view_with_items(
            Vec::new(),
            vec![
                pr_by(3, "alice", "alpha three"),
                pr_by(2, "bob", "beta two"),
                pr_by(1, "alice", "alpha one"),
            ],
        )
    }

    fn list_line(screen: &str, needle: &str) -> String {
        screen
            .lines()
            .find(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("找不到含 {needle:?} 的列：\n{screen}"))
            .split('│')
            .next()
            .unwrap()
            .to_string()
    }

    #[test]
    fn row_columns_are_number_state_labels_author_title() {
        let labels = vec![crate::github::GhLabel {
            name: "alpha".to_string(),
            color: Some("00ff00".to_string()),
        }];
        let mut view = view_with_pr_labels(labels, "The title");

        let row = list_line(&render_to_string_at_width(&mut view, 220), "#1");
        assert!(row.contains("[▮]  ▮  @alice  The title"), "{row:?}");
        assert!(!row.contains('←'), "分支不再出現在列表列：{row:?}");

        view.toggle_label_mode();
        let row = list_line(&render_to_string_at_width(&mut view, 220), "#1");
        assert!(
            pos_of(&row, "#1") < pos_of(&row, "開啟")
                && pos_of(&row, "開啟") < pos_of(&row, "[alpha]")
                && pos_of(&row, "[alpha]") < pos_of(&row, "@alice")
                && pos_of(&row, "@alice") < pos_of(&row, "The title"),
            "{row:?}"
        );
    }

    fn pos_of(row: &str, needle: &str) -> usize {
        row.find(needle)
            .unwrap_or_else(|| panic!("{needle:?} not in {row:?}"))
    }

    #[test]
    fn row_without_labels_leaves_no_empty_label_column() {
        let (mut view, _rx) = three_prs();

        let screen = render_to_string_at_width(&mut view, 100);
        let row = list_line(&screen, "alpha three");

        assert!(row.contains("[▮]  @alice  alpha three"), "{row:?}");
    }

    #[test]
    fn author_column_pads_to_widest_author_so_titles_align() {
        let (mut view, _rx) = view_with_items(
            Vec::new(),
            vec![
                pr_by(2, "alice", "TITLE_A"),
                pr_by(1, "bob-the-builder", "TITLE_B"),
            ],
        );

        let screen = render_to_string_at_width(&mut view, 220);
        let col = |needle: &str| {
            let row = list_line(&screen, needle);
            let byte = row.find(needle).unwrap();
            row[..byte].chars().count()
        };

        assert_eq!(col("TITLE_A"), col("TITLE_B"));
    }

    #[test]
    fn long_author_is_truncated_to_the_column_cap() {
        let (mut view, _rx) = view_with_items(
            Vec::new(),
            vec![pr_by(
                1,
                "github-actions-bot-with-a-very-long-name",
                "TITLE",
            )],
        );

        let row = list_line(&render_to_string_at_width(&mut view, 100), "TITLE");

        assert!(!row.contains("very-long-name"), "{row:?}");
        assert!(row.contains('…'), "{row:?}");
    }

    #[test]
    fn narrow_row_has_no_state_cell_and_unpadded_author() {
        let (mut view, _rx) = view_with_items(
            Vec::new(),
            vec![
                pr_by(2, "alice", "TITLE_A"),
                pr_by(1, "bob-the-builder", "TITLE_B"),
            ],
        );

        let screen = render_to_string_at_width(&mut view, 40);
        let row = list_line(&screen, "TITLE_A");

        assert!(!row.contains("[▮]") && !row.contains("開啟"), "{row:?}");
        assert!(row.contains("@alice TITLE_A"), "{row:?}");
    }

    #[test]
    fn author_filter_cycles_prs_and_keeps_other_tabs_independent() {
        let (mut view, _rx) = three_prs();
        let mut seen = Vec::new();
        for _ in 0..3 {
            view.handle_list_event(UserEvent::AuthorFilter, 1);
            seen.push((view.prs_author.clone(), view.current_list_len()));
        }

        // 依清單出現順序：alice(2) → bob(1) → 所有作者(3)
        assert_eq!(
            seen,
            [
                (Some("alice".to_string()), 2),
                (Some("bob".to_string()), 1),
                (None, 3),
            ]
        );
        assert_eq!(view.issues_author, None);
        assert_eq!(view.branches_author, None);
    }

    #[test]
    fn author_filter_hides_other_authors_and_shows_in_header() {
        let (mut view, _rx) = three_prs();
        view.handle_list_event(UserEvent::AuthorFilter, 1);

        let screen = render_to_string_at_width(&mut view, 100);

        assert!(screen.contains("[@alice]"), "{screen}");
        assert!(screen.contains("alpha three") && screen.contains("alpha one"));
        assert!(!screen.contains("beta two"), "{screen}");
    }

    #[test]
    fn author_filter_applies_to_issues_tab_too() {
        let (mut view, _rx) = view_with_items(
            vec![issue_by(2, "bob", "i-bob"), issue_by(1, "alice", "i-alice")],
            Vec::new(),
        );
        view.active_tab = GitHubTab::Issues;

        view.handle_list_event(UserEvent::AuthorFilter, 1);

        assert_eq!(view.issues_author.as_deref(), Some("bob"));
        assert_eq!(view.filtered_issue_indices, vec![0]);
    }

    #[test]
    fn author_filter_combines_with_search_text() {
        let (mut view, _rx) = three_prs();
        view.search_input = Input::new("three".to_string());
        view.rebuild_filtered_indices();
        assert_eq!(view.filtered_pr_indices, vec![0]);

        view.handle_list_event(UserEvent::AuthorFilter, 1); // alice
        assert_eq!(view.filtered_pr_indices, vec![0]);
        view.handle_list_event(UserEvent::AuthorFilter, 1); // bob：沒有符合 "three"
        assert!(view.filtered_pr_indices.is_empty());
        assert_eq!(view.current_list_len(), 0);
    }

    #[test]
    fn prs_author_filter_is_dropped_when_that_author_disappears_after_reload() {
        let (mut view, _rx) = three_prs();
        view.handle_list_event(UserEvent::AuthorFilter, 1);
        view.handle_list_event(UserEvent::AuthorFilter, 1);
        assert_eq!(view.prs_author.as_deref(), Some("bob"));

        view.update_data(
            Vec::new(),
            vec![pr_by(9, "alice", "only alice")],
            None,
            None,
        );

        assert_eq!(view.prs_author, None);
        assert_eq!(view.current_list_len(), 1);
    }

    /// 既有 bug（#227）：有搜尋字串時 reload 讓清單變短，過期索引會讓 render 越界 panic。
    #[test]
    fn update_data_with_search_text_recomputes_stale_indices() {
        let (mut view, _rx) = three_prs();
        view.search_input = Input::new("alpha".to_string());
        view.rebuild_filtered_indices();
        assert_eq!(view.filtered_pr_indices, vec![0, 2]);

        view.update_data(
            Vec::new(),
            vec![pr_by(9, "alice", "alpha only")],
            None,
            None,
        );

        assert_eq!(view.filtered_pr_indices, vec![0]);
        let screen = render_to_string_at_width(&mut view, 100);
        assert!(screen.contains("alpha only"), "{screen}");
    }

    #[test]
    fn append_pull_requests_extends_filtered_indices() {
        let (mut view, _rx) = three_prs();
        view.prs_next_cursor = Some("c".to_string());
        view.handle_list_event(UserEvent::AuthorFilter, 1); // alice
        assert_eq!(view.filtered_pr_indices, vec![0, 2]);

        view.append_pull_requests(
            vec![pr_by(0, "alice", "alpha zero")],
            None,
            view.request_generation,
        );

        assert_eq!(view.filtered_pr_indices, vec![0, 2, 3]);
    }

    #[test]
    fn data_arriving_keeps_scroll_offset_and_clamps_selection() {
        let prs = (1..=30).rev().map(|n| pr_by(n, "alice", "t")).collect();
        let (mut view, _rx) = view_with_items(Vec::new(), prs);
        view.height = 10;
        view.selected_index = 25;
        view.offset = 20;

        view.append_pull_requests(
            vec![pr_by(0, "alice", "more")],
            None,
            view.request_generation,
        );

        assert_eq!(view.offset, 20, "翻頁不能把捲動位置打回頂端");
        assert_eq!(view.selected_index, 25);
    }

    #[test]
    fn jump_to_issue_clears_the_issues_author_filter() {
        let (mut view, _rx) = view_with_items(
            vec![
                issue_by(3, "alice", "a"),
                issue_by(2, "bob", "b"),
                issue_by(1, "alice", "c"),
            ],
            Vec::new(),
        );
        view.active_tab = GitHubTab::Issues;
        view.handle_list_event(UserEvent::AuthorFilter, 1); // alice
        assert_eq!(view.current_list_len(), 2);

        assert!(view.jump_to_issue(2)); // bob 開的

        assert_eq!(view.issues_author, None);
        assert_eq!(view.selected_index, 1);
        assert_eq!(view.selected_number_and_kind().map(|(n, _)| n), Some(2));
    }

    #[test]
    fn numeric_jump_clears_the_prs_author_filter() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let (mut view, _rx) = three_prs();
        view.handle_list_event(UserEvent::AuthorFilter, 1); // alice
        view.focus = GitHubFocus::Prompt;
        view.search_input = Input::new("2".to_string()); // bob 開的 #2

        view.handle_prompt_event(UserEvent::Confirm, 1, KeyEvent::from(KeyCode::Enter));

        assert_eq!(view.prs_author, None);
        assert_eq!(view.selected_number_and_kind().map(|(n, _)| n), Some(2));
    }

    #[test]
    fn typing_double_quote_in_prompt_reaches_search_input_not_author_filter() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let (mut view, _rx) = three_prs();
        view.focus = GitHubFocus::Prompt;

        view.handle_event(
            UserEventWithCount::new(UserEvent::AuthorFilter, 1),
            KeyEvent::from(KeyCode::Char('"')),
        );

        assert_eq!(view.prs_author, None);
        assert_eq!(view.search_input.value(), "\"");
    }

    #[test]
    fn author_filter_pauses_load_more() {
        let prs = (1..=10).rev().map(|n| pr_by(n, "alice", "t")).collect();
        let (mut view, _rx) = view_with_items(Vec::new(), prs);
        view.prs_next_cursor = Some("c".to_string());
        view.height = 10;
        view.handle_list_event(UserEvent::AuthorFilter, 1);

        view.handle_list_event(UserEvent::GoToBottom, 1);

        assert!(!view.loading_more, "作者篩選期間不翻頁（與搜尋一致）");
    }

    #[test]
    fn next_author_cycles_in_first_seen_order_and_dedups() {
        let authors = ["alice", "bob", "alice", "carol"];
        let step = |cur: Option<&str>| next_author(authors.iter().copied(), cur);

        assert_eq!(step(None).as_deref(), Some("alice"));
        assert_eq!(step(Some("alice")).as_deref(), Some("bob"));
        assert_eq!(step(Some("bob")).as_deref(), Some("carol"));
        assert_eq!(step(Some("carol")), None);
        // 目前的作者已不在清單：回到所有作者
        assert_eq!(step(Some("zed")), None);
        assert_eq!(next_author(std::iter::empty(), None), None);
    }

    // ---- 滑鼠點擊 --------------------------------------------------------

    fn hit_rect(view: &GitHubView<'_>, target: ClickTarget) -> Rect {
        view.click_hits
            .iter()
            .find(|(_, t)| *t == target)
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("命中表裡沒有 {target:?}：{:?}", view.click_hits))
    }

    fn click_target(view: &mut GitHubView<'_>, target: ClickTarget) {
        let rect = hit_rect(view, target);
        view.click(rect.x, rect.y);
    }

    #[test]
    fn click_tab_switches_tab_and_returns_focus_to_list() {
        let (mut view, _rx) = three_prs();
        view.focus = GitHubFocus::Preview;
        render_to_string_at_width(&mut view, 100);

        click_target(&mut view, ClickTarget::Tab(GitHubTab::Issues));
        assert_eq!(view.active_tab, GitHubTab::Issues);
        assert_eq!(view.focus, GitHubFocus::List);
    }

    #[test]
    fn click_list_row_selects_item_without_confirming() {
        let (mut view, rx) = three_prs();
        render_to_string_at_width(&mut view, 100);
        view.preview_offset = 7;

        click_target(&mut view, ClickTarget::Item(2));
        assert_eq!(view.selected_index, 2);
        assert_eq!(view.focus, GitHubFocus::List, "點清單不會進 preview");
        assert_eq!(view.preview_offset, 0);
        assert!(rx.try_recv().is_err(), "點擊只選取，不送任何事件");
    }

    #[test]
    fn click_preview_focuses_preview_and_list_click_takes_it_back() {
        let (mut view, _rx) = three_prs();
        render_to_string_at_width(&mut view, 100);

        click_target(&mut view, ClickTarget::Preview);
        assert_eq!(view.focus, GitHubFocus::Preview);

        render_to_string_at_width(&mut view, 100);
        click_target(&mut view, ClickTarget::Item(1));
        assert_eq!(view.focus, GitHubFocus::List);
        assert_eq!(view.selected_index, 1);
    }

    #[test]
    fn click_more_row_requests_next_page_once() {
        let (mut view, rx) = three_prs();
        view.prs_next_cursor = Some("cursor".into());
        render_to_string_at_width(&mut view, 100);

        click_target(&mut view, ClickTarget::LoadMore);
        assert!(view.loading_more);
        assert!(matches!(rx.try_recv(), Ok(AppEvent::LoadMoreGitHub { .. })));

        render_to_string_at_width(&mut view, 100);
        click_target(&mut view, ClickTarget::LoadMore);
        assert!(rx.try_recv().is_err(), "載入中再點不會重複送出");
    }

    #[test]
    fn click_branch_card_selects_without_opening_anything() {
        let (mut view, rx) = branches_view();
        view.branches = vec![
            test_branch("alpha", 1, 0),
            test_branch("beta", 2, 1),
            test_branch("gamma", 3, 2),
        ];
        render_to_string_at_width(&mut view, 100);

        click_target(&mut view, ClickTarget::Item(2));
        assert_eq!(view.selected_index, 2);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn click_is_ignored_while_prompt_or_checkbox_editing() {
        for focus in [GitHubFocus::Prompt, GitHubFocus::CheckboxEdit] {
            let (mut view, _rx) = three_prs();
            render_to_string_at_width(&mut view, 100);
            let rect = hit_rect(&view, ClickTarget::Item(2));
            view.focus = focus;

            view.click(rect.x, rect.y);
            assert_eq!(view.selected_index, 0, "{focus:?}");
            assert_eq!(view.focus, focus);
        }
    }

    #[test]
    fn click_outside_any_target_is_a_miss() {
        let (mut view, _rx) = three_prs();
        render_to_string_at_width(&mut view, 100);
        view.click(500, 500);
        assert_eq!(view.selected_index, 0);
    }

    // ---- 滑鼠滾輪 --------------------------------------------------------

    /// `n` 個 PR 的清單（寬版，有 preview），畫過一幀。
    fn many_prs(n: u64) -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let prs = (1..=n).rev().map(|i| pr_by(i, "alice", "t")).collect();
        let (mut view, rx) = view_with_items(Vec::new(), prs);
        render_to_string_at_width(&mut view, 100);
        (view, rx)
    }

    fn list_point(view: &GitHubView<'_>) -> (u16, u16) {
        (view.scroll_area.x + 1, view.scroll_area.y)
    }

    #[test]
    fn wheel_on_list_scrolls_the_window_but_not_the_selection_and_clamps() {
        let (mut view, _rx) = many_prs(40);
        let (x, y) = list_point(&view);
        assert!(view.scroll_rows > 0 && view.scroll_rows < 40);

        view.wheel(x, y, 3);
        assert_eq!(view.offset, 3);
        assert_eq!(view.selected_index, 0, "選取不動");

        view.wheel(x, y, 1000);
        assert_eq!(view.offset, 40 - view.scroll_rows, "上限 = 總數 - 一屏");
        view.wheel(x, y, -1000);
        assert_eq!(view.offset, 0);
    }

    #[test]
    fn wheel_on_preview_scrolls_preview_offset_only() {
        let (mut view, _rx) = many_prs(3);
        let preview = hit_rect(&view, ClickTarget::Preview);

        view.wheel(preview.x + 1, preview.y + 1, 6);
        assert_eq!(view.preview_offset, 6);
        assert_eq!((view.offset, view.selected_index), (0, 0));

        view.wheel(preview.x + 1, preview.y + 1, -100);
        assert_eq!(view.preview_offset, 0);
    }

    #[test]
    fn wheel_on_cards_moves_whole_rows_and_pushes_the_selection_along() {
        let (mut view, _rx) = branches_view();
        view.branches = (0..24)
            .map(|i| test_branch(&format!("b{i:02}"), i, 0))
            .collect();
        render_to_string_at_width(&mut view, 100);
        let cols = view.branch_columns();
        let (x, y) = list_point(&view);
        let rows = view.branch_visible_rows();
        assert!(rows > 0 && rows * cols < 24);

        view.wheel(x, y, WHEEL_LINES * 2);
        assert_eq!(view.offset, 2 * cols, "兩格 = 兩整列卡片，offset 對齊列首");
        assert_eq!(
            view.selected_index,
            2 * cols,
            "原選取被捲出畫面 → 貼頂被推著走"
        );

        // render 的 adjust_scroll 不能把視窗拉回去。
        render_to_string_at_width(&mut view, 100);
        assert_eq!(view.offset, 2 * cols);

        view.wheel(x, y, WHEEL_LINES * -100);
        assert_eq!(view.offset, 0);
        assert!(view.selected_index < rows * cols, "往回捲選取貼底");

        view.wheel(x, y, WHEEL_LINES * 100);
        let max_first = 24usize.div_ceil(cols) - rows;
        assert_eq!(view.offset, max_first * cols, "上限 = 最後一屏的列首");
    }

    #[test]
    fn wheel_is_ignored_in_modal_focus_and_outside_the_panes() {
        for focus in [GitHubFocus::Prompt, GitHubFocus::CheckboxEdit] {
            let (mut view, _rx) = many_prs(40);
            let (x, y) = list_point(&view);
            view.focus = focus;
            view.wheel(x, y, 9);
            assert_eq!(view.offset, 0, "{focus:?}");
        }

        let (mut view, _rx) = many_prs(40);
        view.wheel(0, 0, 9); // header 的 tab 列
        view.wheel(500, 500, 9);
        assert_eq!((view.offset, view.preview_offset), (0, 0));
    }

    #[test]
    fn wheel_does_nothing_when_no_list_was_drawn() {
        let (mut view, _rx) = view_with_items(Vec::new(), Vec::new());
        render_to_string_at_width(&mut view, 100); // 空清單：只有置中提示
        view.wheel(10, 10, 9);
        assert_eq!(view.offset, 0);
    }

    #[test]
    fn tab_hit_rects_line_up_with_drawn_labels() {
        let (mut view, _rx) = three_prs();
        let mut terminal = Terminal::new(TestBackend::new(100, TERM_H)).unwrap();
        terminal
            .draw(|f| {
                let area = f.area();
                view.render(f, area, 0);
            })
            .unwrap();
        let buf = terminal.backend().buffer();

        let tabs: Vec<Rect> = view
            .click_hits
            .iter()
            .filter(|(_, t)| matches!(t, ClickTarget::Tab(_)))
            .map(|(r, _)| *r)
            .collect();
        assert_eq!(tabs.len(), 4);
        // 標籤字串本身前後各帶一格空白（`" [1]Issues (0) "`），所以 `[n]` 編號
        // 要正好落在 `rect.x + 1`、`rect.x + 2`——命中範圍與畫出來的位置對得上。
        for (i, rect) in tabs.iter().enumerate() {
            assert_eq!(buf[(rect.x + 1, rect.y)].symbol(), "[", "{rect:?}");
            assert_eq!(
                buf[(rect.x + 2, rect.y)].symbol(),
                (i + 1).to_string(),
                "{rect:?}"
            );
        }
        for pair in tabs.windows(2) {
            assert_eq!(pair[0].right() + 1, pair[1].x, "標籤之間隔一格");
        }
    }

    #[test]
    fn hit_table_is_rebuilt_every_frame() {
        let (mut view, _rx) = three_prs();
        render_to_string_at_width(&mut view, 100);
        assert!(view
            .click_hits
            .iter()
            .any(|(_, t)| matches!(t, ClickTarget::Item(_))));

        // 換到沒有資料的分頁：清單列的舊命中範圍不能留著。
        view.active_tab = GitHubTab::Issues;
        render_to_string_at_width(&mut view, 100);
        assert!(
            view.click_hits
                .iter()
                .all(|(_, t)| matches!(t, ClickTarget::Tab(_))),
            "{:?}",
            view.click_hits
        );
    }

    // ── PR 列表 CI 顏色（#277）────────────────────────────────────────

    fn ci_prs_view(
        prs: Vec<GhPullRequest>,
    ) -> (GitHubView<'static>, std::sync::mpsc::Receiver<AppEvent>) {
        let (tx, rx) = Sender::channel_for_test();
        let data = GitHubData {
            pull_requests: prs,
            ..Default::default()
        };
        let mut view = GitHubView::new(View::Default, data, tx);
        view.active_tab = GitHubTab::PullRequests;
        (view, rx)
    }

    fn pr_with_ci(number: u64, ci: CheckState) -> GhPullRequest {
        GhPullRequest {
            ci: Some(ci),
            ..pr_by(number, "alice", "t")
        }
    }

    fn sent_ci_rows(rx: &std::sync::mpsc::Receiver<AppEvent>) -> Vec<Vec<u64>> {
        rx.try_iter()
            .filter_map(|e| match e {
                AppEvent::LoadGitHubTimeline { ci_rows, .. } => Some(ci_rows),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ci_rows_prefer_rows_near_the_cursor_and_cap_at_the_batch_size() {
        let prs = (0..60)
            .map(|n| pr_with_ci(n, CheckState::Pending))
            .collect();
        let (mut view, _rx) = ci_prs_view(prs);
        view.selected_index = 40;
        let rows = view.ci_rows_to_refresh();
        assert_eq!(rows.len(), CI_BATCH_SIZE);
        assert_eq!(rows[0], 40);
        assert!(rows.iter().all(|&n| (30..=50).contains(&n)), "{rows:?}");
    }

    #[test]
    fn ci_rows_include_filtered_out_pending_rows_last() {
        let mut hidden = pr_with_ci(1, CheckState::Pending);
        hidden.author.login = "bob".to_string();
        let mut merged = pr_with_ci(3, CheckState::Pending);
        merged.state = "MERGED".to_string();
        let (mut view, _rx) = ci_prs_view(vec![
            hidden,
            pr_with_ci(2, CheckState::Passed),
            merged,
            pr_with_ci(4, CheckState::Pending),
        ]);
        view.prs_author = Some("alice".to_string());
        view.rebuild_filtered_indices();
        // 選取的是篩選後第一列 (#2)：它雖是綠色也要帶上
        assert_eq!(view.ci_rows_to_refresh(), vec![2, 4, 1]);
    }

    #[test]
    fn reselecting_refetches_only_pending_prs() {
        for (ci, expected) in [
            (CheckState::Pending, 1),
            (CheckState::Passed, 0),
            (CheckState::Failed, 0),
        ] {
            let (mut view, rx) = ci_prs_view(vec![pr_with_ci(1, ci)]);
            view.append_timeline_items(
                1,
                GhItemKind::PullRequest,
                None,
                timeline_page(Vec::new(), None),
            );
            view.request_timeline_for_selected();
            // 在飛時再切回來不重複送
            view.request_timeline_for_selected();
            assert_eq!(sent_ci_rows(&rx).len(), expected, "{ci:?}");
        }
    }

    #[test]
    fn timeline_response_updates_only_ci_of_listed_rows() {
        let (mut view, _rx) = ci_prs_view(vec![
            pr_with_ci(1, CheckState::Pending),
            pr_with_ci(2, CheckState::Pending),
        ]);
        view.set_pr_draft_flag(2, true);
        view.request_timeline_for_selected();
        view.preview_offset = 3;
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            GhTimelinePage {
                ci_rows: vec![(2, Some(CheckState::Passed))],
                ..timeline_page(Vec::new(), None)
            },
        );
        assert_eq!(view.pull_requests[1].ci, Some(CheckState::Passed));
        assert!(view.pull_requests[1].is_draft);
        assert_eq!(view.pull_requests[0].ci, Some(CheckState::Pending));
        assert_eq!(view.preview_offset, 3);
    }

    #[test]
    fn refresh_with_only_ci_changes_keeps_position_and_timeline() {
        let (mut view, _rx) = ci_prs_view(vec![pr_with_ci(1, CheckState::Pending)]);
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            timeline_page(vec![timeline_commit("aaaaaaa", "PENDING")], None),
        );
        view.preview_offset = 3;
        view.update_data(
            Vec::new(),
            vec![pr_with_ci(1, CheckState::Passed)],
            None,
            None,
        );
        assert_eq!(view.pull_requests[0].ci, Some(CheckState::Passed));
        assert_eq!(view.preview_offset, 3);
        assert_eq!(view.timeline[&(GhItemKind::PullRequest, 1)].items.len(), 1);

        let mut renamed = pr_with_ci(1, CheckState::Failed);
        renamed.title = "new".to_string();
        view.update_data(Vec::new(), vec![renamed], None, None);
        assert_eq!(view.preview_offset, 0);
        assert!(view.timeline[&(GhItemKind::PullRequest, 1)]
            .items
            .is_empty());
    }

    fn ci_rows_page(ci_rows: Vec<(u64, Option<CheckState>)>) -> GhTimelinePage {
        GhTimelinePage {
            ci_rows,
            ..timeline_page(Vec::new(), None)
        }
    }

    fn select_and_load(view: &mut GitHubView<'_>, index: usize) {
        view.selected_index = index;
        view.request_timeline_for_selected();
    }

    #[test]
    fn row_updated_by_another_request_refetches_its_cached_timeline() {
        let (mut view, rx) = ci_prs_view(vec![
            pr_with_ci(1, CheckState::Pending),
            pr_with_ci(2, CheckState::Pending),
        ]);
        select_and_load(&mut view, 0);
        view.append_timeline_items(1, GhItemKind::PullRequest, None, ci_rows_page(Vec::new()));
        select_and_load(&mut view, 1);
        view.append_timeline_items(
            2,
            GhItemKind::PullRequest,
            None,
            ci_rows_page(vec![(1, Some(CheckState::Passed))]),
        );
        sent_ci_rows(&rx);
        select_and_load(&mut view, 0);
        assert_eq!(sent_ci_rows(&rx).len(), 1);
    }

    #[test]
    fn late_response_from_an_older_request_does_not_overwrite_ci() {
        let (mut view, _rx) = ci_prs_view(vec![
            pr_with_ci(1, CheckState::Pending),
            pr_with_ci(2, CheckState::Pending),
        ]);
        select_and_load(&mut view, 0);
        select_and_load(&mut view, 1);
        view.append_timeline_items(
            2,
            GhItemKind::PullRequest,
            None,
            ci_rows_page(vec![(2, Some(CheckState::Pending))]),
        );
        view.append_timeline_items(
            1,
            GhItemKind::PullRequest,
            None,
            ci_rows_page(vec![(2, Some(CheckState::Passed))]),
        );
        assert_eq!(view.pull_requests[1].ci, Some(CheckState::Pending));
    }

    #[test]
    fn slash_opens_shell_from_list_and_preview_but_is_text_while_searching() {
        let (mut view, rx) = three_prs();
        for focus in [GitHubFocus::List, GitHubFocus::Preview] {
            view.focus = focus;
            press(&mut view, UserEvent::ShellToggle);
            assert!(
                rx.try_iter().any(|e| matches!(e, AppEvent::OpenShell)),
                "{focus:?}"
            );
        }
        view.focus = GitHubFocus::Prompt;
        press(&mut view, UserEvent::ShellToggle);
        assert!(!rx.try_iter().any(|e| matches!(e, AppEvent::OpenShell)));
    }

    #[test]
    fn selected_number_follows_selection_and_is_none_without_a_visible_item() {
        let (mut view, _rx) = three_prs();
        view.selected_index = 1;
        assert_eq!(view.selected_number(), Some(2));

        // 篩到零筆時 `actual_index` 會回 0，不能因此拿到第一筆
        view.search_input = Input::new("zzz".to_string());
        view.recompute_filtered_indices();
        view.selected_index = 0;
        assert_eq!(view.current_list_len(), 0);
        assert_eq!(view.selected_number(), None);

        view.search_input = Input::default();
        view.recompute_filtered_indices();
        for tab in [GitHubTab::Issues, GitHubTab::Branches, GitHubTab::Ci] {
            view.active_tab = tab;
            assert_eq!(view.selected_number(), None, "{tab:?} 沒有資料");
        }
    }

    #[test]
    fn selection_stays_visible_after_the_list_shrinks_to_nothing_and_grows_back() {
        let prs = (1..=10).map(|n| pr_by(n, "alice", "title")).collect();
        let (mut view, _rx) = view_with_items(Vec::new(), prs);
        view.selected_index = 9;
        for height in [6, 4, 3, 2, 1] {
            view.height = height;
            view.adjust_scroll();
            assert!(view.offset <= 9, "height={height} offset={}", view.offset);
        }
        view.height = 20;
        view.adjust_scroll();
        assert!(view.offset <= 9 && 9 < view.offset + view.list_rows());
    }
}
