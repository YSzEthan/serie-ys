use std::{
    borrow::Cow,
    cell::Cell,
    ffi::OsStr,
    fmt::{self, Debug, Formatter},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use ratatui::crossterm::event::KeyEvent;
use rust_i18n::t;
use rustc_hash::FxHashSet;
use serde::{
    de::{self, Deserializer, Visitor},
    Deserialize,
};

use crate::git::{CommitHash, GitDirs};
use crate::widget::commit_list::ChildPickOption;

/// 驅動 UI 動畫（跑馬燈等）的 tick 事件間隔。
pub const TICK_INTERVAL: Duration = Duration::from_millis(100);

/// watchdog 的輪詢間隔。要夠短，SIGTERM 才不會等太久才生效。
const WATCHDOG_INTERVAL: Duration = Duration::from_millis(200);

/// 心跳停多久就判定 event thread 卡死。event thread 正常每 `TICK_INTERVAL`
/// （100ms）至少跳一次，這裡留了 20 倍餘裕。
const WATCHDOG_STALL_TIMEOUT: Duration = Duration::from_secs(2);

/// 送出 Quit 之後留給正常退出路徑的寬限時間，逾時就自己收尾。
const WATCHDOG_GRACE: Duration = Duration::from_millis(300);

/// watcher 事件粗分兩級，見 `classify_event`。`Ord` 讓一批事件用 `.max()`
/// 就能取代「集合聯集」：working changes 是相對 HEAD 算的，HEAD 一動就
/// 可能變，所以 `Full` 涵蓋了 `WorkingTree` 想表達的一切，值大的那個
/// 天生就是聯集結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// 只需要重新跑 `git status`：目前只有存檔會落在這一類。
    WorkingTree,
    /// HEAD／refs／commit 圖可能變了，需要完整重載。
    Full,
}

#[derive(Debug)]
pub enum AppEvent {
    Key(KeyEvent),
    /// 滑鼠左鍵按下（螢幕座標）。拖曳、移動、右鍵一律在輸入 thread 丟掉。
    Click {
        col: u16,
        row: u16,
    },
    /// 滑鼠滾輪（螢幕座標）。`delta` 是格數，正數往下、負數往上。輸入 thread
    /// 每個事件只送 ±1，同位置連續的滾輪由 `Receiver::recv` 合併成一個。
    Wheel {
        col: u16,
        row: u16,
        delta: i16,
    },
    Resize(usize),
    Tick,
    Quit,
    OpenDetail,
    CloseDetail,
    OpenUserCommand(usize),
    CloseUserCommand,
    OpenRefs,
    CloseRefs,
    OpenCreateTag,
    CloseCreateTag,
    OpenDeleteTag,
    CloseDeleteTag,
    OpenDeleteRef {
        ref_name: String,
        ref_type: crate::git::RefType,
    },
    /// remote branch 的 `ls-remote` 檢查完成（背景 thread 送出），可以開刪除對話框。
    OpenDeleteRefReady {
        ref_name: String,
        remote_state: crate::git::RemoteState,
    },
    CloseDeleteRef,
    OpenHelp,
    CloseHelp,
    OpenGitHub,
    CloseGitHub,
    OpenShell,
    CloseShell,
    /// 背景 thread 跑完 shell 指令了——不帶 payload，純喚醒；結果本身走
    /// `ShellView` 自己持有的 `mpsc::Receiver`。見 `view/shell.rs` 頂端註解。
    ShellOutputReady,
    /// 更新後（或全新安裝）第一次啟動時該顯示的 release notes——見
    /// `update::pending_release_notes`。`body` 是編譯期常數
    /// （`include_str!` 讀 `CHANGELOG.md`），不必轉成 `String`。
    OpenReleaseNotes {
        body: &'static str,
    },
    CloseReleaseNotes,
    RefreshGitHub {
        state: crate::github::StateFilter,
    },
    GitHubDataLoaded {
        data: crate::github::GitHubData,
        warnings: Vec<String>,
    },
    LoadMoreGitHub {
        kind: crate::github::GhItemKind,
        generation: u64,
    },
    GitHubMoreIssuesLoaded {
        items: Vec<crate::github::GhIssue>,
        next_cursor: Option<String>,
        generation: u64,
    },
    GitHubMorePrsLoaded {
        items: Vec<crate::github::GhPullRequest>,
        next_cursor: Option<String>,
        generation: u64,
    },
    /// Branches 分頁的資料獨立於 issue／PR 的 refresh：逐 branch 算 diff 可能
    /// 很慢，不能拖住另外兩個分頁，也不該被 state filter 的切換觸發重算。
    LoadGitHubBranches,
    GitHubBranchesLoaded {
        result: Result<(Vec<crate::github::GhBranch>, bool), String>,
    },
    /// CI 監測 tab 的載入。快取與重跑觀察期都在 view 手上，由 `App` 收到事件
    /// 時向 view 取（`GitHubView::ci_snapshot`），事件本身只帶 generation。
    LoadGitHubCi {
        generation: u64,
    },
    GitHubCiLoaded {
        generation: u64,
        result: Result<Vec<crate::github::CiEntry>, String>,
    },
    /// 開重跑 CI 的選擇 prompt；兩份 run id 已由 view 依卡片的 check 算好。
    OpenCiRerunPrompt {
        number: u64,
        failed_runs: Vec<u64>,
        all_runs: Vec<u64>,
    },
    CiRerunRequested {
        number: u64,
        run_ids: Vec<u64>,
        scope: crate::github::RerunScope,
    },
    GitHubCiRerunDone {
        number: u64,
        result: Result<usize, String>,
    },
    LoadGitHubTimeline {
        number: u64,
        kind: crate::github::GhItemKind,
        after: Option<String>,
        /// 同一個請求順便更新 CI 顏色的 PR 編號。
        ci_rows: Vec<u64>,
    },
    GitHubTimelineLoaded {
        number: u64,
        kind: crate::github::GhItemKind,
        /// 原樣帶回請求時的 `after`——回應自己知道是不是第一頁，不用靠
        /// entry 上的旗標猜，避免刷新跟「載入更多」交錯時猜錯。
        after: Option<String>,
        page: crate::github::GhTimelinePage,
    },
    GitHubTimelineFailed {
        number: u64,
        kind: crate::github::GhItemKind,
        error: String,
    },
    GitHubFlash {
        message: String,
        is_error: bool,
    },
    GitHubLoadFailed {
        error: String,
    },
    BatchToggleCheckboxes {
        number: u64,
        kind: crate::github::GhItemKind,
        checkbox_indices: Vec<usize>,
    },
    CheckboxToggled {
        number: u64,
        kind: crate::github::GhItemKind,
        new_body: String,
    },
    SelectNewerCommit,
    SelectOlderCommit,
    SelectParentCommit,
    SelectChildCommit,
    ToggleMark,
    SelectChildCommitByHash {
        hash: CommitHash,
    },
    CopyToClipboard {
        name: String,
        value: String,
    },
    OpenUrl(String),
    /// 手動觸發一次 Full 重載（`r` 鍵、對話框操作完成……）；不帶 payload
    /// ——換資料時要帶的 view context 改在真的要換的那一刻，從當下的
    /// `App::view` 現拿（`View::take_refresh_context`），不再靠事件 payload
    /// 一路往前傳，見 `reload::Reloader::request_full`。
    Refresh,
    /// `w` 鍵：手動切換精簡模式（#215）。
    ToggleCondensed,
    /// resize 停住一小段時間之後，檢查寬度是否跨過窄螢幕門檻。
    CondensedCheck,
    ClearStatusLine,
    /// 訊息、游標在訊息內的 byte 位置、右側的 transient 訊息。
    UpdateStatusInput(String, usize, Option<String>),
    NotifyInfo(String),
    /// 切換類的一閃即逝提示：只留 `BRIEF_NOTIFICATION_TTL`，不是預設的 15 秒。
    NotifyInfoBrief(String),
    NotifySuccess(String),
    NotifyWarn(String),
    NotifyError(String),
    ShowPendingOverlay {
        message: String,
    },
    HidePendingOverlay,
    FetchAll,
    Pull,
    Push,
    OpenRepoWeb,
    CheckoutCommit {
        target: String,
    },
    /// watcher 偵測到變化，或背景 git 操作（`spawn_git_task`）成功後自己
    /// 觸發的重新整理。`Scope` 見該型別文件；`at` 是這次變化實際發生的時間
    /// （watcher 用 debounce 視窗的起點，`spawn_git_task` 用送出當下）。
    /// `Scope::Full` 原樣轉給 `reload::Reloader::request_full`，「已經被
    /// 上一次成功載入涵蓋」的過濾在那個 worker 內部做，不在這裡。
    AutoRefresh {
        scope: Scope,
        at: Instant,
    },
    /// `reload::Reloader` 背景跑完一次 `git status`。結果本身不隨事件走，
    /// 收到後向 `Reloader::latest()` 拿——事件只是「該去看一眼」的信號。
    WorkingChangesReady,
    /// Full 重載 worker（`reload::Reloader`）狀態改變——開始跑、跑完、
    /// 或失敗——都送一次。不帶 payload，收到後向 `Reloader::full_status()`
    /// 拿；純粹是「該重畫一次狀態列」的信號（`App::run()` 的事件迴圈非
    /// `Tick` 事件本來就會重畫），處理端不必特別做什麼。
    FullReloadStatus,
    OpenRefPicker {
        options: Vec<String>,
        kind: RefCopyKind,
    },
    OpenCheckoutPicker {
        options: Vec<String>,
        kind: CheckoutPickKind,
    },
    /// 未截斷的候選清單——1-9 的數字鍵上限是 `StatusLineState::open_child_picker`
    /// 的責任（呼叫端有 List/Detail/UserCommand 三處，收在單一消費端避免抄三份
    /// `.take(9)`），不是這裡。
    OpenChildPicker {
        options: Vec<ChildPickOption>,
    },
    OpenRelatedPicker {
        items: Vec<RelatedItem>,
    },
    GitHubJumpToIssue {
        number: u64,
    },
    OpenDeleteBranch {
        names: Vec<String>,
    },
    OpenDeleteBranchPicker {
        options: Vec<String>,
        total: usize,
    },
    OpenDeleteBranchConfirm {
        name: String,
    },
    OpenMergePrMethodPicker {
        number: u64,
        /// merge 與刪遠端 branch 的目標 repo 都由它決定。
        url: String,
        head_ref: String,
        /// PR head branch 目前指向的 commit id（GraphQL `headRefOid`），供
        /// `app::local_branch_delete_check` 判斷本地同名分支能不能直接強刪。
        head_ref_oid: String,
        state: crate::github::StateFilter,
        /// false = fork／head 是 default branch／head==base，UI 直接跳過
        /// delete-remote-branch 那一問，見 `github::head_branch_deletable`。
        remote_deletable: bool,
    },
    OpenToggleStatePrompt {
        number: u64,
        kind: crate::github::GhItemKind,
        action: crate::github::StateAction,
        filter_state: crate::github::StateFilter,
    },
    OpenTogglePrDraftPrompt {
        number: u64,
        action: crate::github::PrDraftAction,
        filter_state: crate::github::StateFilter,
    },
    /// 觸發一次更新檢查——啟動時的自動檢查直接 spawn thread，不經過這裡；
    /// 這個只給 `U` 鍵／`UserEvent::CheckUpdate` 用，走 `global_app_event`
    /// 才能受 `is_browsing_view`／`is_input_mode` 守衛，不會在文字輸入框裡
    /// 把打的 `U` 吃掉。
    CheckUpdate,
    /// 持續運作期間每隔一個 `interval` 再檢查一次——`send_after` 自我重新
    /// 武裝，不是 detached thread + `loop { sleep }`（那會有 wall clock vs
    /// 單調時鐘的落差、多實例流量放大、且要真的等一個 interval 才驗得到）。
    /// 沒有鍵盤／`UserEvent` 對應：只有 `lib.rs::run()` 排第一次、
    /// 處理它的地方排下一次，使用者無法直接觸發。
    PeriodicUpdateCheck,
    /// 磁碟上的執行檔是不是已經被別的 ysgit 實例／手動部署換掉、寫完整、
    /// 跑得起來，是的話就 `exec` 過去——跟 `PeriodicUpdateCheck` 同一種
    /// `send_after` 自我重新武裝的鏈，只在 `auto_restart` 開著時武裝。
    ///
    /// **刻意沒有 payload**：判準（`update::replacement_ready()`）是單次
    /// stat 加兩個守衛，每一輪都無狀態，不需要累加器——順便避開一個陷阱：
    /// 累加器若放在 `App` 欄位會被 `Ret::Refresh` 重建清掉（見
    /// `AutoFetchClock` 的 doc comment），在頻繁 refresh 的活躍 repo 上會
    /// 變成「乾淨測試 repo 驗得過、真實工作 repo 永遠不動」那種 bug。
    ///
    /// 只有 `lib.rs::run()` 排第一次、處理它的地方排下一次，使用者無法
    /// 直接觸發。
    ExeReplacedCheck,
    /// 執行檔被 `AppEvent::ExeReplacedCheck` 自動 exec 換掉之後，新
    /// process 啟動時顯示的一次性通知，讓使用者知道畫面重置的原因
    /// （見 `lib.rs::run()` 讀環境變數那段）。獨立於 `ShowPendingOverlay`
    /// ——後者的 Cancel 鍵會送「Operation continues in background」，
    /// 用在「已經做完的事」上語意是錯的。
    ShowNoticeOverlay {
        message: String,
    },
    /// 有新版才送——見 `update::check_for_update`。
    OpenUpdatePrompt {
        tag: String,
    },
    /// 開始下載＋替換執行檔。兩個觸發來源：使用者在更新提示按下確認，或
    /// `mode = Auto` 查到新版直接送（跳過詢問）。理由與守衛見
    /// `update::spawn_check` 和處理端 `app.rs::spawn_update_download`。
    UpdateRequested {
        tag: String,
    },
    /// 下載＋替換執行檔完成——帶替換後的路徑（供離開前 exec 用）與版本號
    /// （供重啟提示顯示 `Updated to {tag}. Restart now?`）。
    UpdateInstalled {
        tag: String,
        exe: PathBuf,
    },
    /// 使用者在重啟提示按下確認。
    RestartRequested {
        exe: PathBuf,
    },
    /// draft 切換成功後就地更新列表，補上 RefreshGitHub 完成前的空窗。
    PrDraftToggled {
        number: u64,
        is_draft: bool,
    },
    /// 使用者在狀態列 prompt 裡按下確認、請求執行——跟上面 `PrDraftToggled`
    /// 這類「已完成」的結果事件不同時態，命名故意用 `Requested` 而非
    /// `Confirmed` 拉開差異。
    DeleteBranchRequested {
        name: String,
        force: bool,
    },
    MergePrRequested {
        number: u64,
        url: String,
        state: crate::github::StateFilter,
        method: crate::github::MergeMethod,
        /// `Some((name, force_safe))` = 要刪本地的這條 branch；`force_safe`
        /// 由 `app::local_branch_delete_check` 依 `headRefOid` 算好，不是
        /// 使用者選項——`true` 代表本地 tip 就是這次被 merge 的版本，可以
        /// 直接 `-D`；`false` 代表本地有額外內容，只能嘗試安全的 `-d`。
        delete_local_branch: Option<(String, bool)>,
        /// `Some(head_ref)` = 要刪遠端的這條 branch；`None` = 不刪。
        delete_remote_branch: Option<String>,
        /// `Some("origin/<head_ref>")` = 要刪本機的 remote-tracking ref；`None` = 不刪。
        delete_tracking_ref: Option<String>,
    },
    ToggleItemStateRequested {
        number: u64,
        kind: crate::github::GhItemKind,
        action: crate::github::StateAction,
        filter_state: crate::github::StateFilter,
    },
    TogglePrDraftRequested {
        number: u64,
        action: crate::github::PrDraftAction,
        filter_state: crate::github::StateFilter,
    },
    /// 持續運作期間每隔一個 interval 再檢查一次遠端有沒有變化——跟
    /// `PeriodicUpdateCheck` 同一種鏈：`send_after` 自我重新武裝，不是
    /// detached thread + `loop { sleep }`。
    ///
    /// **不帶 payload**——比對用的基準指紋活在 `AutoFetchClock`（共享
    /// 狀態，見該處文件），不再靠 event payload 一路往前傳。這個事件單純
    /// 是「叫醒」：處理端先問 `AutoFetchClock::remaining()`，deadline 還沒
    /// 到（代表手動 fetch 觸發的重算把它往後推過）就睡到真正的 deadline，
    /// 到了才真的 `spawn_poll`。種子由 `lib.rs::run()` 排第一次，之後每一
    /// 輪由 `auto_fetch::rearm` 排下一次——`spawn_due_fetch` 真的跑過
    /// `git fetch` 才會在 worker 尾端呼叫它，其餘兩處（忙碌跳過、沒有
    /// 差異）都在主執行緒當場呼叫；只有真的執行網路動作的那條路徑需要
    /// 等 worker 收尾才重新武裝，否則 `interval` 太短、單一 remote 逾時
    /// 預算又不小時，會讓兩輪 poll 疊在一起。
    AutoFetchPoll,
    /// `auto_fetch::spawn_poll` 的背景 thread 只做 `ls-remote`、不做任何
    /// 比對（`None` = 失敗），比對留給主執行緒用「現在」的
    /// `AutoFetchClock::baseline()` 去做——不是 worker 出發時讀到的那份
    /// 快照，`spawn_resync` 可能在這段 `ls-remote` 期間已經把基準改掉。
    /// 唯一的比對點只有一個，才不會有兩處判準各自為政（例如其中一處沒
    /// 把「基準暫時是 `None`」當成不可比較）。
    ///
    /// 真的判定有差異之後要不要蓋 overlay 跑 fetch，是 `can_interrupt()`
    /// 這個只有在主執行緒才問得準的判斷——拆成「背景只做 I/O、主執行緒做
    /// 全部決策」兩階段，就是為了讓這個判斷跟「真的蓋上去」之間沒有交還
    /// 控制權給事件迴圈的空隙。
    AutoFetchPolled {
        fingerprint: Option<String>,
    },
    /// `auto_fetch` 真的判定要 fetch、且 `git fetch` 成功了——沒有變化、
    /// 不可打斷跳過、或任何一步失敗都不送這個事件（見 `auto_fetch` 模組
    /// 文件）。成功不顯示訊息，處理端只負責重新載入。
    AutoFetchCompleted,
    /// 手動 `fetch_all()` 成功後送出——等同「一輪 auto-fetch 已經跑過」，
    /// 讓倒數重新計算、比對基準重新計算，不能讓已排定的舊排程再判定一次
    /// 同一批差異、跳出重複的 overlay。只接手動 fetch，見
    /// `app.rs::spawn_git_task` 的 `on_success` 掛鉤。
    AutoFetchResync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelatedGroup {
    Parent,
    Sub,
    Linked,
}

impl RelatedGroup {
    pub fn label(self) -> Cow<'static, str> {
        match self {
            RelatedGroup::Parent => t!("event.related.parent"),
            RelatedGroup::Sub => t!("event.related.sub"),
            RelatedGroup::Linked => t!("event.related.linked"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RelatedItem {
    pub number: u64,
    pub state: String,
    pub group: RelatedGroup,
}

#[derive(Debug, Clone, Copy)]
pub enum RefCopyKind {
    Local,
    Remote,
    Tag,
}

impl RefCopyKind {
    pub fn copy_label(self) -> Cow<'static, str> {
        match self {
            RefCopyKind::Local => t!("event.copy_label.local"),
            RefCopyKind::Remote => t!("event.copy_label.remote"),
            RefCopyKind::Tag => t!("event.copy_label.tag"),
        }
    }

    pub fn picker_prompt(self) -> Cow<'static, str> {
        match self {
            RefCopyKind::Local => t!("event.pick_prompt.local"),
            RefCopyKind::Remote => t!("event.pick_prompt.remote"),
            RefCopyKind::Tag => t!("event.pick_prompt.tag"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutPickKind {
    Branch,
    Tag,
}

impl CheckoutPickKind {
    pub fn picker_prompt(self) -> Cow<'static, str> {
        match self {
            CheckoutPickKind::Branch => t!("event.checkout_prompt.branch"),
            CheckoutPickKind::Tag => t!("event.checkout_prompt.tag"),
        }
    }
}

#[derive(Clone)]
pub struct Sender {
    tx: mpsc::Sender<AppEvent>,
}

impl Sender {
    pub fn send(&self, event: AppEvent) {
        let _ = self.tx.send(event);
    }

    /// 在背景 thread 上，延遲一段時間後送出事件。
    pub fn send_after(&self, event: AppEvent, delay: std::time::Duration) {
        let tx = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            tx.send(event);
        });
    }
}

impl Debug for Sender {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Sender")
    }
}

/// 下一輪 auto-fetch 的預定時間，加上目前比對用的基準指紋。狀態列的倒數
/// 讀 `remaining()`；`auto_fetch` 模組的 poll worker 讀／寫 `baseline`。
///
/// `EventController` 內部狀態的輕量把手，能被背景 thread clone 走
/// （`EventController` 本身不是 `Clone`，`handle`／`term_signal` 這些欄位
/// 綁著整個 process 的生命週期，塞不進 `'static` thread closure）。存在
/// 這裡還有第二個、更硬的理由：`App` 每次 `AppEvent::Refresh` 都會被
/// `lib.rs::run()` 整個重建，watcher 一有動靜就發生。deadline／baseline
/// 若存在 `App` 欄位，每次重建就歸零，倒數與基準都會消失最長達一整個
/// interval。`EventController` 建在那個迴圈外面，跨重建存活。
///
/// `baseline` 為什麼活在這裡而不是像過去那樣靠 `AppEvent` payload
/// 一路往前傳：一旦有兩個寫入者（背景輪詢與手動 fetch 觸發的重算）,
/// 它就不再是「單一鏈的累加器」，是共享狀態，該用共享狀態的容器裝，
/// 不該另外發明一個世代號去標記「哪一份累加器才算數」。`None` = 正在
/// 重算基準（resync 進行中），這段期間任何一輪 `ls-remote` 比對出的
/// 「有差異」都不可信，一律當作「還不能判斷」處理。
///
/// `Default` = 沒 arm 過，`remaining()` 恆為 `None`、`baseline()` 恆為
/// `None`，語意等同「沒開 auto-fetch」——不是危險狀態，所以對正式程式碼
/// 開放也無妨。
#[derive(Debug, Clone, Default)]
pub struct AutoFetchClock(Arc<Mutex<AutoFetchClockState>>);

#[derive(Debug, Default)]
struct AutoFetchClockState {
    deadline: Option<Instant>,
    baseline: Option<String>,
}

impl AutoFetchClock {
    /// 排下一輪 poll，只推 deadline——`rearm()` 每輪都呼叫。**刻意不碰
    /// baseline**：早期版本這裡是讀出目前基準再原封不動寫回去（想表達
    /// 「不動它」），但那是兩次獨立上鎖的 read-modify-write，會在
    /// `spawn_due_fetch`／`spawn_resync` 剛好插進中間時把它們寫入的新值
    /// （或剛清成的 `None`）蓋回舊值——一次真實的 lost update，會讓
    /// `spawn_resync` 用來關窗的 `None` 保護失效。baseline 只有
    /// `begin_resync`／`set_baseline` 能動，`arm` 完全不摸它就不會有這個
    /// 問題。
    pub fn arm(&self, at: Instant) {
        self.0.lock().unwrap().deadline = Some(at);
    }

    /// 手動 fetch 觸發重算（`spawn_resync`）與啟動種子的唯一入口：同一個
    /// 臨界區內把 deadline 往後推、baseline 清成 `None`——兩者必須原子
    /// 一起做，分開寫會有上面 `arm()` 說的那個窗口。回傳前一個基準，讓
    /// 背景重算失敗時能把它原封不動放回去。
    pub fn begin_resync(&self, at: Instant) -> Option<String> {
        let mut s = self.0.lock().unwrap();
        s.deadline = Some(at);
        std::mem::take(&mut s.baseline)
    }

    /// `None` = 沒開 auto-fetch，或還沒排過第一輪。
    ///
    /// 已過期回 `Some(ZERO)`——`saturating_duration_since` 本來就是這個
    /// 語意，不必手寫 `if at > now` 去製造特殊情況。過期期間正是 worker
    /// 在跑 ls-remote／fetch 的時候，`00:00` 就是「正在抓」。
    pub fn remaining(&self) -> Option<Duration> {
        // 臨界區只做一次讀取，持鎖期間不呼叫任何東西——理由同
        // `EventController` 對 mutex 中毒的註解。
        let at = self.0.lock().unwrap().deadline;
        at.map(|at| at.saturating_duration_since(Instant::now()))
    }

    /// 目前的基準指紋，給 worker 開始一輪 `ls-remote` 比對前 clone 一份。
    pub fn baseline(&self) -> Option<String> {
        self.0.lock().unwrap().baseline.clone()
    }

    /// worker 算完之後回填基準；`deadline` 不受影響——它只由 `arm()`／
    /// `begin_resync()` 動。
    pub fn set_baseline(&self, baseline: Option<String>) {
        self.0.lock().unwrap().baseline = baseline;
    }
}

#[cfg(test)]
impl Sender {
    pub(crate) fn channel_for_test() -> (Self, mpsc::Receiver<AppEvent>) {
        let (tx, rx) = mpsc::channel();
        (Sender { tx }, rx)
    }
}

pub struct Receiver {
    rx: mpsc::Receiver<AppEvent>,
    /// 合併滾輪時讀到、但不屬於這一批的事件；下次 `recv` 先交出去，順序不變。
    pending: Cell<Option<AppEvent>>,
}

impl Receiver {
    fn new(rx: mpsc::Receiver<AppEvent>) -> Self {
        Self {
            rx,
            pending: Cell::new(None),
        }
    }

    /// 取下一個事件。滾輪會把 channel 裡緊接著、同位置的滾輪一併累加：
    /// 積壓發生在 render 慢、事件堆在 channel 的時候（觸控板一甩幾十個），
    /// 不合併就是幾十次完整重畫。累加後 `delta == 0`（上下相消）就不送。
    fn recv(&self) -> AppEvent {
        loop {
            let first = self
                .pending
                .take()
                .unwrap_or_else(|| self.rx.recv().unwrap_or(AppEvent::Quit));
            let AppEvent::Wheel {
                col,
                row,
                mut delta,
            } = first
            else {
                return first;
            };
            while let Ok(next) = self.rx.try_recv() {
                match next {
                    AppEvent::Wheel {
                        col: c,
                        row: r,
                        delta: d,
                    } if (c, r) == (col, row) => delta = delta.saturating_add(d),
                    other => {
                        self.pending.set(Some(other));
                        break;
                    }
                }
            }
            if delta != 0 {
                return AppEvent::Wheel { col, row, delta };
            }
        }
    }
}

impl Debug for Receiver {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Receiver")
    }
}

#[derive(Debug)]
pub struct EventController {
    tx: Sender,
    rx: Receiver,
    stop: Arc<AtomicBool>,
    handle: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
    /// 下一輪 auto-fetch 的預定時間與比對基準，狀態列倒數、`auto_fetch`
    /// 模組共用。無條件建好：沒開 auto-fetch 時只是沒人 `arm`，
    /// `remaining()`／`baseline()` 恆為 `None`，不是需要特判的狀態。見
    /// `AutoFetchClock`。
    auto_fetch_clock: AutoFetchClock,
    term_signal: Arc<AtomicBool>,
    heartbeat: Arc<AtomicU64>,
}

/// 請主 thread 正常收工，`WATCHDOG_GRACE` 內沒收工就結束程序。
///
/// event thread 還活著時它自己也會送 Quit，重複送無妨；重點是卡死時也有人送。
///
/// `restore_terminal` 必須是「終端現在歸 serie 所有」。終端已經消失時還原會失敗，
/// 無所謂；SIGTERM 那條路徑則非還原不可，否則留下一個 raw mode 的爛攤子。**但
/// suspend 期間不行** —— 那時 `suspend()` 已經把終端還原並交給外部程式（編輯器
/// 等），再送一次 `LeaveAlternateScreen` / `disable_raw_mode` 是拆掉還在跑的子行程
/// 的終端狀態，然後 `exit(0)` 把它變成孤兒。
fn force_quit(tx: &Sender, restore_terminal: bool) -> ! {
    tx.send(AppEvent::Quit);
    thread::sleep(WATCHDOG_GRACE);
    if restore_terminal {
        let _ = ratatui::crossterm::execute!(
            std::io::stdout(),
            ratatui::crossterm::event::DisableMouseCapture,
            ratatui::crossterm::terminal::LeaveAlternateScreen,
        );
        let _ = ratatui::crossterm::terminal::disable_raw_mode();
    }
    std::process::exit(0);
}

impl EventController {
    pub fn init() -> Self {
        let (tx, rx) = mpsc::channel();
        let tx = Sender { tx };
        let rx = Receiver::new(rx);

        let term_signal = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        {
            let _ =
                signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&term_signal));
            let _ =
                signal_hook::flag::register(signal_hook::consts::SIGHUP, Arc::clone(&term_signal));
        }

        let controller = EventController {
            tx: tx.clone(),
            rx,
            stop: Arc::new(AtomicBool::new(false)),
            handle: Arc::new(Mutex::new(None)),
            auto_fetch_clock: AutoFetchClock::default(),
            term_signal,
            heartbeat: Arc::new(AtomicU64::new(0)),
        };
        controller.start();
        controller.start_watchdog();

        controller
    }

    /// event thread 卡死時的唯一出路。
    ///
    /// crossterm 的 mio event source 在 stdin EOF 時會卡在內層 read 迴圈裡
    /// （`read` 回 `Ok(0)` 既不 break 也不檢查 timeout，見 crossterm 0.29 的
    /// `event/source/unix/mio.rs`），`poll()` 永遠不返回。這表示 event thread
    /// 沒有任何自救機會：`stop` / `term_signal` 都在 loop 頂端檢查，而控制流
    /// 根本回不到那裡。terminal 被關掉後程式就這樣吃滿一顆核心，SIGTERM 也
    /// 只是設了個沒人讀的 flag。
    ///
    /// 所以改由一個獨立 thread 從外面看心跳。它同時涵蓋 event thread panic
    /// （panic 後心跳一樣停住，主 thread 原本會永久 park 在 `recv` 上）。
    ///
    /// 監看範圍只涵蓋 event thread 的讀取迴圈。主 thread 的 tty **寫入**一律不在內
    /// —— 寫入可以在終端還活著時阻塞（Ctrl-S/XOFF、pty buffer 滿），正常運行期間也
    /// 沒有人在看，所以 `suspend()` 的終端還原同樣不受監看。那是刻意的一致性，
    /// 不是漏網。
    fn start_watchdog(&self) {
        let heartbeat = self.heartbeat.clone();
        let stop = self.stop.clone();
        let term_signal = self.term_signal.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut last = heartbeat.load(Ordering::Relaxed);
            let mut last_change = Instant::now();
            loop {
                thread::sleep(WATCHDOG_INTERVAL);

                if term_signal.load(Ordering::Acquire) {
                    // 這道檢查刻意在 stop 閘門之前，所以 suspend 期間也會走到 ——
                    // 而那時終端歸外部程式所有，不能還原。
                    force_quit(&tx, !stop.load(Ordering::Acquire));
                }

                // suspend 期間 event thread 本來就該停著，不是卡死 —— 心跳來自
                // event thread，分不出「卡死」與「使用者 suspend 去編輯了半小時」。
                // 盲區有限：`term_signal` 檢查刻意放在這道閘門之前，而終端被關掉時
                // 前景 process group 收到的正是 SIGHUP，所以 suspend 期間終端死掉
                // 照樣一個 `WATCHDOG_INTERVAL` 內收工。
                let now = heartbeat.load(Ordering::Relaxed);
                if now != last || stop.load(Ordering::Acquire) {
                    (last, last_change) = (now, Instant::now());
                    continue;
                }

                if last_change.elapsed() >= WATCHDOG_STALL_TIMEOUT {
                    // 上面的閘門已經濾掉 stop 為 true 的情況，終端確定歸 serie。
                    force_quit(&tx, true);
                }
            }
        });
    }

    pub fn start(&self) {
        self.stop.store(false, Ordering::Release);
        let stop = self.stop.clone();
        let tx = self.tx.clone();
        let term_signal = self.term_signal.clone();
        let heartbeat = self.heartbeat.clone();
        let handle = thread::spawn(move || {
            let tick_interval = TICK_INTERVAL;
            let mut last_tick = Instant::now();
            loop {
                // 心跳：外部的 watchdog 靠它判斷這個 thread 是否還活著。
                heartbeat.fetch_add(1, Ordering::Relaxed);
                if stop.load(Ordering::Acquire) {
                    break;
                }
                if term_signal.load(Ordering::Acquire) {
                    tx.send(AppEvent::Quit);
                    break;
                }
                match ratatui::crossterm::event::poll(tick_interval) {
                    Ok(true) => match ratatui::crossterm::event::read() {
                        Ok(e) => match e {
                            ratatui::crossterm::event::Event::Key(key) => {
                                tx.send(AppEvent::Key(key));
                            }
                            ratatui::crossterm::event::Event::Mouse(m)
                                if m.kind
                                    == ratatui::crossterm::event::MouseEventKind::Down(
                                        ratatui::crossterm::event::MouseButton::Left,
                                    ) =>
                            {
                                tx.send(AppEvent::Click {
                                    col: m.column,
                                    row: m.row,
                                });
                            }
                            ratatui::crossterm::event::Event::Mouse(m) => {
                                use ratatui::crossterm::event::MouseEventKind;
                                let delta = match m.kind {
                                    MouseEventKind::ScrollDown => 1,
                                    MouseEventKind::ScrollUp => -1,
                                    _ => 0,
                                };
                                if delta != 0 {
                                    tx.send(AppEvent::Wheel {
                                        col: m.column,
                                        row: m.row,
                                        delta,
                                    });
                                }
                            }
                            ratatui::crossterm::event::Event::Resize(w, _) => {
                                tx.send(AppEvent::Resize(w as usize));
                            }
                            _ => {}
                        },
                        Err(e) => {
                            panic!("Failed to read event: {e}");
                        }
                    },
                    Ok(false) => {}
                    Err(e) => {
                        panic!("Failed to poll event: {e}");
                    }
                }
                if last_tick.elapsed() >= tick_interval {
                    tx.send(AppEvent::Tick);
                    last_tick = Instant::now();
                }
            }
        });
        *self.handle.lock().unwrap() = Some(handle);
    }

    pub fn resume(&self) {
        ratatui::crossterm::execute!(
            std::io::stdout(),
            ratatui::crossterm::terminal::EnterAlternateScreen
        )
        .unwrap();
        ratatui::crossterm::terminal::enable_raw_mode().unwrap();

        // 提前清掉 stop，讓 watchdog 在 drain 期間就恢復監看：drain 走的是主 thread
        // 上的 crossterm poll/read，會踩到同一個 EOF 自旋。此刻沒有 event thread 在
        // 跳心跳，但 watchdog 在 stop 為 true 時每輪都刷新計時，離
        // `WATCHDOG_STALL_TIMEOUT` 還有近一整個週期，而 drain + start 是微秒等級。
        // 位置必須在上面兩個終端還原之後：主 thread 的 tty 寫入不納入監看
        // （見 `start_watchdog`）。
        self.stop.store(false, Ordering::Release);
        self.drain_crossterm_event();
        self.start();
    }

    pub fn suspend(&self) {
        self.stop();

        ratatui::crossterm::terminal::disable_raw_mode().unwrap();
        ratatui::crossterm::execute!(
            std::io::stdout(),
            ratatui::crossterm::terminal::LeaveAlternateScreen
        )
        .unwrap();
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.lock().unwrap().take() {
            // 不 unwrap：event thread 在 poll/read 出錯時會 panic，unwrap 會把它轉成
            // 主 thread panic，整個程式就因為 event thread 打了個嗝而死。更糟的是
            // 這裡還握著 `self.handle` 的 mutex guard —— 在 guard 存活期間 panic 會
            // 毒化那把鎖，之後每次 `lock().unwrap()` 都跟著炸。忽略之後 suspend 照樣
            // 走完，`resume()` 的 `start()` 會生一條乾淨的新 thread。
            let _ = handle.join();
        }
    }

    fn drain_crossterm_event(&self) {
        while let Ok(true) = ratatui::crossterm::event::poll(std::time::Duration::from_millis(0)) {
            let _ = ratatui::crossterm::event::read();
        }
    }

    pub fn sender(&self) -> Sender {
        self.tx.clone()
    }

    pub fn send(&self, event: AppEvent) {
        self.tx.send(event);
    }

    pub fn recv(&self) -> AppEvent {
        self.rx.recv()
    }

    /// `repo_root` 解不出 `GitDirs`（極舊版 git，或根本不在 work tree
    /// 裡）就不啟動 watcher——沒有 watcher，使用者仍然能用，只是外部變更
    /// 不會自動反映，比裝一個永遠比不中路徑的 watcher 誠實。
    pub fn start_git_watcher(&self, repo_root: &Path) {
        if let Some(dirs) = GitDirs::resolve(repo_root) {
            start_git_watcher(self.tx.clone(), dirs);
        }
    }

    /// 狀態列倒數與 auto-fetch worker 共用的 deadline／基準把手，見
    /// `AutoFetchClock` 文件。
    pub fn auto_fetch_clock(&self) -> AutoFetchClock {
        self.auto_fetch_clock.clone()
    }
}

/// `notify_debouncer_mini` 的 debounce 視窗：一批 fs 事件最多在這段時間內
/// 被合併成一次。`AutoRefresh::at` 用 `Instant::now() - DEBOUNCE_WINDOW`
/// 估這批事件底層變化實際發生的時間（視窗起點，不是視窗關閉、事件真正
/// 送出的這一刻）——`App::request_full` 拿它跟上一次 Full 重載的開始時間
/// 比對，才濾得掉「已經被那次重載涵蓋」的事件。
const DEBOUNCE_WINDOW: Duration = Duration::from_millis(500);

fn start_git_watcher(tx: Sender, dirs: GitDirs) {
    use notify_debouncer_mini::new_debouncer;

    let mut ignored = read_gitignore_name_hints(&dirs.toplevel.join(".gitignore"));
    // .gitignore 已涵蓋使用者專案噪音；這裡只兜底 macOS 系統檔案。
    for name in [".DS_Store", ".AppleDouble", ".Spotlight-V100", ".Trashes"] {
        ignored.insert(name.to_string());
    }

    thread::spawn(move || {
        let (debounce_tx, debounce_rx) = std::sync::mpsc::channel();

        let mut debouncer = match new_debouncer(DEBOUNCE_WINDOW, debounce_tx) {
            Ok(d) => d,
            Err(_) => return,
        };

        // 監看 toplevel；git dir／common dir 在 toplevel 之外時（linked
        // worktree、submodule）一併監看，否則那邊的變化完全看不到。三個
        // 根目錄可能互相重疊（一般 repo 三者相同），`starts_with` 已經
        // 涵蓋「完全相同」的情況，不用另外判斷相等。
        let mut roots = vec![dirs.toplevel.clone()];
        if !dirs.common_dir.starts_with(&dirs.toplevel) {
            roots.push(dirs.common_dir.clone());
        }
        if !dirs.git_dir.starts_with(&dirs.toplevel) && !dirs.git_dir.starts_with(&dirs.common_dir)
        {
            roots.push(dirs.git_dir.clone());
        }

        for root in &roots {
            if debouncer
                .watcher()
                .watch(root, notify::RecursiveMode::Recursive)
                .is_err()
            {
                return;
            }
        }

        // 不再自己節流——`WorkingTree` 交給 `reload::Reloader` 的
        // `MIN_INTERVAL`，`Full` 交給同一個 `Reloader` 的 `FULL_COOLDOWN`
        // （`App::request_full`），兩者各自決定跑多快，watcher 只管分類
        // 跟轉送，不重複做一層前緣節流把視窗內最後一次變更吃掉。
        loop {
            match debounce_rx.recv() {
                Ok(Ok(events)) => {
                    // 一批事件取 max：`Full` 涵蓋 `WorkingTree`，等同集合聯集。
                    let Some(scope) = events
                        .iter()
                        .filter_map(|e| classify_event(e, &dirs, &ignored))
                        .max()
                    else {
                        continue;
                    };
                    let at = Instant::now()
                        .checked_sub(DEBOUNCE_WINDOW)
                        .unwrap_or_else(Instant::now);
                    tx.send(AppEvent::AutoRefresh { scope, at });
                }
                Ok(Err(_)) => {
                    // watcher 自己出錯（例如 inode 被回收），沒辦法再信任
                    // 增量事件，保守當 Full 處理；`at = now()`——這種情況
                    // 不該被任何「已經涵蓋」的判斷濾掉。
                    tx.send(AppEvent::AutoRefresh {
                        scope: Scope::Full,
                        at: Instant::now(),
                    });
                }
                Err(_) => break,
            }
        }
    });
}

/// 先走快速路徑：在任何 syscall 之前，先對原始 event path 做便宜的字串檢查；
/// 只有留下來的路徑才 canonicalize（跟三個目錄比較需要，macOS 上
/// `/tmp` → `/private/tmp` 這類 symlink 才站得住腳）。
///
/// `None` 是忽略；`Some(scope)` 由呼叫端跟同一批事件的其他結果取 max。
fn classify_event(
    e: &notify_debouncer_mini::DebouncedEvent,
    dirs: &GitDirs,
    ignored: &FxHashSet<String>,
) -> Option<Scope> {
    use notify_debouncer_mini::DebouncedEventKind;

    if e.kind != DebouncedEventKind::Any {
        return None;
    }
    if e.path.extension() == Some(OsStr::new("lock")) {
        return None;
    }
    // macOS 在 HFS+ 上用 tar/cp 產生的 AppleDouble 檔案（._foo）。
    if e.path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("._"))
    {
        return None;
    }
    if path_has_ignored_component(&e.path, &dirs.toplevel, ignored) {
        return None;
    }

    let path = e.path.canonicalize().unwrap_or_else(|_| e.path.clone());

    // 依序比對「自己的 git dir → common dir → toplevel」：linked worktree
    // 的私有狀態（`HEAD`／`index`）在 `git_dir`；跟其他 worktree 共用的
    // `refs`／`objects` 在 `common_dir`；一般 repo 三者相同，`git_dir` 這
    // 一步就會接住所有 `.git` 底下的路徑，後面兩步是死路但無害。
    if let Ok(rel) = path.strip_prefix(&dirs.git_dir) {
        return classify_git_dir_relative(rel);
    }
    if let Ok(rel) = path.strip_prefix(&dirs.common_dir) {
        return classify_git_dir_relative(rel);
    }
    if let Ok(rel) = path.strip_prefix(&dirs.toplevel) {
        if rel.as_os_str().is_empty() || rel == Path::new(".mailmap") {
            return Some(Scope::Full);
        }
        // canonicalize 之後路徑可能改變，要重新檢查是否含被忽略的路徑片段。
        return (!path_has_ignored_component(&path, &dirs.toplevel, ignored))
            .then_some(Scope::WorkingTree);
    }
    // 三個根目錄都不是前綴——watcher 只監看這三個根，理論上不會發生，
    // 保守當 Full。
    Some(Scope::Full)
}

/// git dir（自己的或 common dir）內部路徑分類，`rel` 是已經 `strip_prefix`
/// 過的相對路徑。有些規則要看兩三層——`refs/heads/**` 要 Full、
/// `refs/prefetch/**`（`git maintenance` 每小時寫的）要忽略、
/// `logs/refs/stash` 要 Full 但其餘 `logs/**` 忽略——所以用 slice pattern
/// 逐段比對，不能只看第一段。
///
/// 空的 `refs`／`logs`（目錄本身的事件，沒有更深的路徑）歸類為忽略：
/// watcher 是遞迴監看，目錄底下的實際內容變化一定會再各自觸發一次帶完整
/// 路徑的事件，這裡不用為了目錄本身的 mtime 變動就觸發一次 Full。
///
/// `worktrees/**` 在這裡忽略：對主 worktree 來說，這條規則濾掉的是「其他」
/// linked worktree 的私有 git dir——自己的私有路徑在 `classify_event` 裡
/// 已經被 `git_dir` 接住，不會走到這裡比對 `common_dir`；而 linked
/// worktree 自己的私有 git dir（`common_dir/worktrees/<name>`）底下不會再
/// 有一層 `worktrees/`，所以這條規則不會誤傷自己的 `worktrees/<name>/HEAD`。
fn classify_git_dir_relative(rel: &Path) -> Option<Scope> {
    let comps: Vec<&str> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();

    match comps.as_slice() {
        [] => Some(Scope::Full), // git dir 本身
        ["HEAD"] | ["packed-refs"] | ["shallow"] => Some(Scope::Full),
        ["reftable", ..] => Some(Scope::Full),
        ["refs", "heads" | "remotes" | "tags" | "replace", ..] => Some(Scope::Full),
        ["refs", "stash"] => Some(Scope::Full), // 是檔案，不是目錄
        ["refs", ..] => None,
        ["logs", "refs", "stash"] => Some(Scope::Full),
        ["logs", ..] => None,
        ["index"] | ["info", "exclude"] => Some(Scope::WorkingTree),
        [name] if name.starts_with("sharedindex.") => Some(Scope::WorkingTree),
        ["objects", ..]
        | ["worktrees", ..]
        | ["hooks", ..]
        | ["rebase-merge", ..]
        | ["rebase-apply", ..]
        | ["sequencer", ..]
        | ["fsmonitor--daemon", ..]
        | ["fsmonitor--daemon.ipc"]
        | ["gc.pid"]
        | ["gc.log"]
        | ["lfs", ..]
        | ["modules", ..]
        | ["FETCH_HEAD"]
        | ["ORIG_HEAD"] => None,
        [name] if name.contains("EDITMSG") || name.contains("_MSG") => None,
        _ => Some(Scope::Full), // 未知路徑，保守當 Full
    }
}

/// 從 .gitignore 收集純目錄／檔案名稱。Glob 模式、路徑、
/// 否定條目一律故意跳過 —— 這只是雜訊過濾的提示，
/// 不是完整的 gitignore 解析器。最終正確性交給 `git status` 判斷。
fn read_gitignore_name_hints(path: &Path) -> FxHashSet<String> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return FxHashSet::default();
    };
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            if line.starts_with('!')
                || line.contains(['*', '?', '['])
                || line.trim_end_matches('/').contains('/')
            {
                return None;
            }
            Some(line.trim_end_matches('/').to_string())
        })
        .collect()
}

fn path_has_ignored_component(path: &Path, repo_root: &Path, ignored: &FxHashSet<String>) -> bool {
    let rel = path.strip_prefix(repo_root).unwrap_or(path);
    rel.components().any(|c| match c {
        Component::Normal(name) => name.to_str().is_some_and(|n| ignored.contains(n)),
        _ => false,
    })
}

// 由使用者按鍵輸入觸發的事件
//
// `PartialOrd`／`Ord` 是給 wizard 的 keybind 編輯器排序用（`BTreeMap<UserEvent, _>`
// 記錄本次 session 改過哪些 action）——derive 出來的順序就是這裡的宣告順序，
// 跟 `assets/default-keybind.toml` 的檔案順序一致，不需要另外定義排序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UserEvent {
    ForceQuit,
    Quit,
    HelpToggle,
    Cancel,
    Close,
    NavigateUp,
    NavigateDown,
    NavigateRight,
    NavigateLeft,
    SelectUp,
    SelectDown,
    GoToTop,
    GoToBottom,
    GoToParent,
    GoToChild,
    GoToHead,
    ScrollUp,
    ScrollDown,
    PageUp,
    PageDown,
    HalfPageUp,
    HalfPageDown,
    GoToNext,
    GoToPrevious,
    Confirm,
    RefList,
    RefListPrev,
    Search,
    Filter,
    AuthorFilter,
    UserCommand(usize),
    IgnoreCaseToggle,
    FuzzyToggle,
    TargetToggle,
    MarkToggle,
    Refresh,
    ShortCopy,
    FullCopy,
    BranchCopy,
    FullBranchCopy,
    TagCopy,
    CreateTag,
    DeleteTag,
    DeleteRef,
    RemoteRefsToggle,
    CondensedToggle,
    GitHubToggle,
    ShellToggle,
    TaskListToggle,
    DetailPaneToggle,
    Fetch,
    Pull,
    Push,
    OpenRepoWeb,
    Checkout,
    MergePr,
    ToggleIssueState,
    TogglePrDraft,
    CiRerun,
    ToggleCommitLog,
    ToggleLabelMode,
    CheckUpdate,
    Unknown,
}

impl UserEvent {
    /// 這個事件在 config 檔中的名稱，與 `Deserialize` 接受的字串互為反向。
    /// 窮盡 match：新增事件時這裡不編譯，就不會漏掉。
    /// `Unknown` 沒有對應名稱（它是無綁定按鍵的內部訊號）。
    pub fn config_name(self) -> Option<String> {
        let name = match self {
            UserEvent::ForceQuit => "force_quit",
            UserEvent::Quit => "quit",
            UserEvent::HelpToggle => "help_toggle",
            UserEvent::Cancel => "cancel",
            UserEvent::Close => "close",
            UserEvent::NavigateUp => "navigate_up",
            UserEvent::NavigateDown => "navigate_down",
            UserEvent::NavigateRight => "navigate_right",
            UserEvent::NavigateLeft => "navigate_left",
            UserEvent::SelectUp => "select_up",
            UserEvent::SelectDown => "select_down",
            UserEvent::GoToTop => "go_to_top",
            UserEvent::GoToBottom => "go_to_bottom",
            UserEvent::GoToParent => "go_to_parent",
            UserEvent::GoToChild => "go_to_child",
            UserEvent::GoToHead => "go_to_head",
            UserEvent::ScrollUp => "scroll_up",
            UserEvent::ScrollDown => "scroll_down",
            UserEvent::PageUp => "page_up",
            UserEvent::PageDown => "page_down",
            UserEvent::HalfPageUp => "half_page_up",
            UserEvent::HalfPageDown => "half_page_down",
            UserEvent::GoToNext => "go_to_next",
            UserEvent::GoToPrevious => "go_to_previous",
            UserEvent::Confirm => "confirm",
            UserEvent::RefList => "ref_list",
            UserEvent::RefListPrev => "ref_list_prev",
            UserEvent::Search => "search",
            UserEvent::Filter => "filter",
            UserEvent::AuthorFilter => "author_filter",
            UserEvent::UserCommand(n) => return Some(format!("user_command_{n}")),
            UserEvent::IgnoreCaseToggle => "ignore_case_toggle",
            UserEvent::FuzzyToggle => "fuzzy_toggle",
            UserEvent::TargetToggle => "target_toggle",
            UserEvent::MarkToggle => "mark_toggle",
            UserEvent::Refresh => "refresh",
            UserEvent::ShortCopy => "short_copy",
            UserEvent::FullCopy => "full_copy",
            UserEvent::BranchCopy => "branch_copy",
            UserEvent::FullBranchCopy => "full_branch_copy",
            UserEvent::TagCopy => "tag_copy",
            UserEvent::CreateTag => "create_tag",
            UserEvent::DeleteTag => "delete_tag",
            UserEvent::DeleteRef => "delete_ref",
            UserEvent::RemoteRefsToggle => "remote_refs_toggle",
            UserEvent::CondensedToggle => "condensed_toggle",
            UserEvent::GitHubToggle => "github_toggle",
            UserEvent::ShellToggle => "shell_toggle",
            UserEvent::TaskListToggle => "task_list_toggle",
            UserEvent::DetailPaneToggle => "detail_pane_toggle",
            UserEvent::Fetch => "fetch",
            UserEvent::Pull => "pull",
            UserEvent::Push => "push",
            UserEvent::OpenRepoWeb => "open_repo_web",
            UserEvent::Checkout => "checkout",
            UserEvent::MergePr => "merge_pr",
            UserEvent::ToggleIssueState => "toggle_issue_state",
            UserEvent::CiRerun => "ci_rerun",
            UserEvent::TogglePrDraft => "toggle_pr_draft",
            UserEvent::ToggleCommitLog => "toggle_commit_log",
            UserEvent::ToggleLabelMode => "toggle_label_mode",
            UserEvent::CheckUpdate => "check_update",
            UserEvent::Unknown => return None,
        };
        Some(name.to_string())
    }

    /// wizard 的 keybind 編輯器用的中文說明——跟 `src/view/help.rs` 的
    /// `BindingSpec` 不是同一份：後者的粒度是 (view, event)，同一個 event
    /// 在不同畫面說明不同（`NavigateLeft` 在 help 是「關閉說明」、在 list
    /// 是「向左移動」），這裡要的是跟畫面無關、獨立成立的單一描述。窮盡
    /// match：新增事件時這裡不編譯，就不會漏掉。`UserCommand(n)` 沒有固定
    /// 文字可寫（名稱要查設定檔），交給呼叫端另外組。
    pub fn description(self) -> Option<Cow<'static, str>> {
        let s = match self {
            UserEvent::ForceQuit => t!("event.desc.force_quit"),
            UserEvent::Quit => t!("event.desc.quit"),
            UserEvent::HelpToggle => t!("event.desc.help_toggle"),
            UserEvent::Cancel => t!("event.desc.cancel"),
            UserEvent::Close => t!("event.desc.close"),
            UserEvent::NavigateUp => t!("event.desc.navigate_up"),
            UserEvent::NavigateDown => t!("event.desc.navigate_down"),
            UserEvent::NavigateRight => t!("event.desc.navigate_right"),
            UserEvent::NavigateLeft => t!("event.desc.navigate_left"),
            UserEvent::SelectUp => t!("event.desc.select_up"),
            UserEvent::SelectDown => t!("event.desc.select_down"),
            UserEvent::GoToTop => t!("event.desc.go_to_top"),
            UserEvent::GoToBottom => t!("event.desc.go_to_bottom"),
            UserEvent::GoToParent => t!("event.desc.go_to_parent"),
            UserEvent::GoToChild => t!("event.desc.go_to_child"),
            UserEvent::GoToHead => t!("event.desc.go_to_head"),
            UserEvent::ScrollUp => t!("event.desc.scroll_up"),
            UserEvent::ScrollDown => t!("event.desc.scroll_down"),
            UserEvent::PageUp => t!("event.desc.page_up"),
            UserEvent::PageDown => t!("event.desc.page_down"),
            UserEvent::HalfPageUp => t!("event.desc.half_page_up"),
            UserEvent::HalfPageDown => t!("event.desc.half_page_down"),
            UserEvent::GoToNext => t!("event.desc.go_to_next"),
            UserEvent::GoToPrevious => t!("event.desc.go_to_previous"),
            UserEvent::Confirm => t!("event.desc.confirm"),
            UserEvent::RefList => t!("event.desc.ref_list"),
            UserEvent::RefListPrev => t!("event.desc.ref_list_prev"),
            UserEvent::Search => t!("event.desc.search"),
            UserEvent::Filter => t!("event.desc.filter"),
            UserEvent::AuthorFilter => t!("event.desc.author_filter"),
            UserEvent::UserCommand(_) => return None,
            UserEvent::IgnoreCaseToggle => t!("event.desc.ignore_case_toggle"),
            UserEvent::FuzzyToggle => t!("event.desc.fuzzy_toggle"),
            UserEvent::TargetToggle => t!("event.desc.target_toggle"),
            UserEvent::MarkToggle => t!("event.desc.mark_toggle"),
            UserEvent::Refresh => t!("event.desc.refresh"),
            UserEvent::ShortCopy => t!("event.desc.short_copy"),
            UserEvent::FullCopy => t!("event.desc.full_copy"),
            UserEvent::BranchCopy => t!("event.desc.branch_copy"),
            UserEvent::FullBranchCopy => t!("event.desc.full_branch_copy"),
            UserEvent::TagCopy => t!("event.desc.tag_copy"),
            UserEvent::CreateTag => t!("event.desc.create_tag"),
            UserEvent::DeleteTag => t!("event.desc.delete_tag"),
            UserEvent::DeleteRef => t!("event.desc.delete_ref"),
            UserEvent::RemoteRefsToggle => t!("event.desc.remote_refs_toggle"),
            UserEvent::CondensedToggle => t!("event.desc.condensed_toggle"),
            UserEvent::GitHubToggle => t!("event.desc.git_hub_toggle"),
            UserEvent::ShellToggle => t!("event.desc.shell_toggle"),
            UserEvent::TaskListToggle => t!("event.desc.task_list_toggle"),
            UserEvent::DetailPaneToggle => t!("event.desc.detail_pane_toggle"),
            UserEvent::Fetch => t!("event.desc.fetch"),
            UserEvent::Pull => t!("event.desc.pull"),
            UserEvent::Push => t!("event.desc.push"),
            UserEvent::OpenRepoWeb => t!("event.desc.open_repo_web"),
            UserEvent::Checkout => t!("event.desc.checkout"),
            UserEvent::MergePr => t!("event.desc.merge_pr"),
            UserEvent::ToggleIssueState => t!("event.desc.toggle_issue_state"),
            UserEvent::CiRerun => t!("event.desc.ci_rerun"),
            UserEvent::TogglePrDraft => t!("event.desc.toggle_pr_draft"),
            UserEvent::ToggleCommitLog => t!("event.desc.toggle_commit_log"),
            UserEvent::ToggleLabelMode => t!("event.desc.toggle_label_mode"),
            UserEvent::CheckUpdate => t!("event.desc.check_update"),
            UserEvent::Unknown => return None,
        };
        Some(s)
    }
}

impl<'de> Deserialize<'de> for UserEvent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct UserEventVisitor;

        impl<'de> Visitor<'de> for UserEventVisitor {
            type Value = UserEvent;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a string representing a user event")
            }

            fn visit_str<E>(self, value: &str) -> Result<UserEvent, E>
            where
                E: de::Error,
            {
                if value.starts_with("user_command_") {
                    if let Some(num) = parse_user_command_number(value) {
                        Ok(UserEvent::UserCommand(num))
                    } else {
                        let msg = t!("event.err.invalid_user_command", value = value);
                        Err(de::Error::custom(msg))
                    }
                } else {
                    match value {
                        "force_quit" => Ok(UserEvent::ForceQuit),
                        "quit" => Ok(UserEvent::Quit),
                        "help_toggle" => Ok(UserEvent::HelpToggle),
                        "cancel" => Ok(UserEvent::Cancel),
                        "close" => Ok(UserEvent::Close),
                        "navigate_up" => Ok(UserEvent::NavigateUp),
                        "navigate_down" => Ok(UserEvent::NavigateDown),
                        "navigate_right" => Ok(UserEvent::NavigateRight),
                        "navigate_left" => Ok(UserEvent::NavigateLeft),
                        "select_up" => Ok(UserEvent::SelectUp),
                        "select_down" => Ok(UserEvent::SelectDown),
                        "go_to_top" => Ok(UserEvent::GoToTop),
                        "go_to_bottom" => Ok(UserEvent::GoToBottom),
                        "go_to_parent" => Ok(UserEvent::GoToParent),
                        "go_to_child" => Ok(UserEvent::GoToChild),
                        "go_to_head" => Ok(UserEvent::GoToHead),
                        "scroll_up" => Ok(UserEvent::ScrollUp),
                        "scroll_down" => Ok(UserEvent::ScrollDown),
                        "page_up" => Ok(UserEvent::PageUp),
                        "page_down" => Ok(UserEvent::PageDown),
                        "half_page_up" => Ok(UserEvent::HalfPageUp),
                        "half_page_down" => Ok(UserEvent::HalfPageDown),
                        "go_to_next" => Ok(UserEvent::GoToNext),
                        "go_to_previous" => Ok(UserEvent::GoToPrevious),
                        "confirm" => Ok(UserEvent::Confirm),
                        "ref_list" | "ref_list_toggle" => Ok(UserEvent::RefList),
                        "ref_list_prev" => Ok(UserEvent::RefListPrev),
                        "search" => Ok(UserEvent::Search),
                        "filter" => Ok(UserEvent::Filter),
                        "author_filter" => Ok(UserEvent::AuthorFilter),
                        "ignore_case_toggle" => Ok(UserEvent::IgnoreCaseToggle),
                        "fuzzy_toggle" => Ok(UserEvent::FuzzyToggle),
                        "target_toggle" => Ok(UserEvent::TargetToggle),
                        "mark_toggle" => Ok(UserEvent::MarkToggle),
                        "refresh" => Ok(UserEvent::Refresh),
                        "short_copy" => Ok(UserEvent::ShortCopy),
                        "full_copy" => Ok(UserEvent::FullCopy),
                        "branch_copy" => Ok(UserEvent::BranchCopy),
                        "full_branch_copy" => Ok(UserEvent::FullBranchCopy),
                        "tag_copy" => Ok(UserEvent::TagCopy),
                        "create_tag" => Ok(UserEvent::CreateTag),
                        "delete_tag" => Ok(UserEvent::DeleteTag),
                        "delete_ref" => Ok(UserEvent::DeleteRef),
                        "remote_refs_toggle" => Ok(UserEvent::RemoteRefsToggle),
                        "condensed_toggle" => Ok(UserEvent::CondensedToggle),
                        "github_toggle" => Ok(UserEvent::GitHubToggle),
                        "shell_toggle" => Ok(UserEvent::ShellToggle),
                        "task_list_toggle" => Ok(UserEvent::TaskListToggle),
                        "detail_pane_toggle" => Ok(UserEvent::DetailPaneToggle),
                        "fetch" => Ok(UserEvent::Fetch),
                        "pull" => Ok(UserEvent::Pull),
                        "push" => Ok(UserEvent::Push),
                        "open_repo_web" => Ok(UserEvent::OpenRepoWeb),
                        "checkout" => Ok(UserEvent::Checkout),
                        "merge_pr" => Ok(UserEvent::MergePr),
                        "toggle_issue_state" => Ok(UserEvent::ToggleIssueState),
                        "ci_rerun" => Ok(UserEvent::CiRerun),
                        "toggle_pr_draft" => Ok(UserEvent::TogglePrDraft),
                        "toggle_commit_log" => Ok(UserEvent::ToggleCommitLog),
                        "toggle_label_mode" => Ok(UserEvent::ToggleLabelMode),
                        "check_update" => Ok(UserEvent::CheckUpdate),
                        _ => {
                            let msg = t!("event.err.unknown_user_event", value = value);
                            Err(de::Error::custom(msg))
                        }
                    }
                }
            }
        }

        deserializer.deserialize_str(UserEventVisitor)
    }
}

fn parse_user_command_number(s: &str) -> Option<usize> {
    if let Some(num_str) = s.strip_prefix("user_command_") {
        if let Ok(n) = num_str.parse::<usize>() {
            return Some(n);
        }
    }
    if let Some(num_str) = s.strip_prefix("user_command_view_toggle_") {
        if let Ok(n) = num_str.parse::<usize>() {
            return Some(n);
        }
    }
    None
}

impl UserEvent {
    pub fn is_countable(&self) -> bool {
        matches!(
            self,
            UserEvent::NavigateUp
                | UserEvent::NavigateDown
                | UserEvent::ScrollUp
                | UserEvent::ScrollDown
                | UserEvent::GoToParent
                | UserEvent::GoToChild
                | UserEvent::PageUp
                | UserEvent::PageDown
                | UserEvent::HalfPageUp
                | UserEvent::HalfPageDown
        )
    }
}

/// 事件被處理的畫面，跟 `View` 的 variant 一一對應（`View::Default` 除外）。
///
/// 同一顆鍵可以綁給不同畫面各自處理的事件（commit 清單的 `CreateTag` 與 GitHub
/// 介面的 `ToggleLabelMode` 共用 `t`）。只有「同一個畫面都處理」或「其中一個是
/// 全域事件」才算衝突，見 [`UserEvent::conflicts_with`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyScope {
    List,
    Detail,
    Refs,
    GitHub,
    CreateTag,
    DeleteTag,
    DeleteRef,
    Help,
    UserCommand,
    Shell,
    ReleaseNotes,
}

impl KeyScope {
    pub const ALL: [KeyScope; 11] = [
        KeyScope::List,
        KeyScope::Detail,
        KeyScope::Refs,
        KeyScope::GitHub,
        KeyScope::CreateTag,
        KeyScope::DeleteTag,
        KeyScope::DeleteRef,
        KeyScope::Help,
        KeyScope::UserCommand,
        KeyScope::Shell,
        KeyScope::ReleaseNotes,
    ];

    /// 這個畫面是否處理 `event`。不含全域事件（見 [`UserEvent::is_global`]）。
    ///
    /// 新增事件、或讓某個 view 多處理一個事件時，這張表要同步改；
    /// `view::help` 的 `scope_consumes_matches_help` 測試會比對它與說明頁。
    pub fn consumes(self, event: UserEvent) -> bool {
        use UserEvent as E;
        match self {
            KeyScope::List => matches!(
                event,
                E::NavigateDown
                    | E::NavigateUp
                    | E::NavigateRight
                    | E::SelectDown
                    | E::SelectUp
                    | E::GoToTop
                    | E::GoToBottom
                    | E::GoToHead
                    | E::GoToParent
                    | E::GoToChild
                    | E::GoToNext
                    | E::GoToPrevious
                    | E::RefList
                    | E::Search
                    | E::Filter
                    | E::FuzzyToggle
                    | E::IgnoreCaseToggle
                    | E::TargetToggle
                    | E::ShortCopy
                    | E::FullCopy
                    | E::BranchCopy
                    | E::FullBranchCopy
                    | E::TagCopy
                    | E::CreateTag
                    | E::DeleteTag
                    | E::DeleteRef
                    | E::RemoteRefsToggle
                    | E::CondensedToggle
                    | E::Fetch
                    | E::Pull
                    | E::Push
                    | E::OpenRepoWeb
                    | E::Checkout
                    | E::MarkToggle
                    | E::Refresh
                    | E::ShellToggle
                    | E::UserCommand(_)
            ),
            KeyScope::Detail => matches!(
                event,
                E::Close
                    | E::DetailPaneToggle
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::NavigateRight
                    | E::NavigateLeft
                    | E::SelectDown
                    | E::SelectUp
                    | E::HalfPageDown
                    | E::HalfPageUp
                    | E::PageDown
                    | E::PageUp
                    | E::GoToNext
                    | E::GoToPrevious
                    | E::GoToParent
                    | E::GoToChild
                    | E::ShortCopy
                    | E::FullCopy
                    | E::BranchCopy
                    | E::FullBranchCopy
                    | E::TagCopy
                    | E::RemoteRefsToggle
                    | E::CondensedToggle
                    | E::RefList
                    | E::MarkToggle
                    | E::Refresh
                    | E::OpenRepoWeb
                    | E::ShellToggle
            ),
            KeyScope::Refs => matches!(
                event,
                E::RefList
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::NavigateRight
                    | E::NavigateLeft
                    | E::SelectDown
                    | E::SelectUp
                    | E::Checkout
                    | E::DeleteRef
                    | E::DeleteTag
                    | E::Refresh
            ),
            KeyScope::GitHub => matches!(
                event,
                E::ShellToggle
                    | E::Close
                    | E::RefList
                    | E::RefListPrev
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::NavigateRight
                    | E::NavigateLeft
                    | E::SelectDown
                    | E::SelectUp
                    | E::PageDown
                    | E::PageUp
                    | E::HalfPageDown
                    | E::HalfPageUp
                    | E::GoToTop
                    | E::GoToBottom
                    | E::Search
                    | E::Filter
                    | E::AuthorFilter
                    | E::ShortCopy
                    | E::FullCopy
                    | E::TagCopy
                    | E::DetailPaneToggle
                    | E::Refresh
                    | E::Fetch
                    | E::OpenRepoWeb
                    | E::MergePr
                    | E::ToggleIssueState
                    | E::CiRerun
                    | E::TogglePrDraft
                    | E::ToggleCommitLog
                    | E::ToggleLabelMode
            ),
            KeyScope::CreateTag => matches!(
                event,
                E::NavigateDown | E::NavigateUp | E::NavigateRight | E::NavigateLeft
            ),
            KeyScope::DeleteTag => matches!(
                event,
                E::NavigateDown
                    | E::NavigateUp
                    | E::NavigateRight
                    | E::NavigateLeft
                    | E::SelectDown
                    | E::SelectUp
            ),
            KeyScope::DeleteRef => matches!(
                event,
                E::NavigateDown | E::NavigateUp | E::NavigateRight | E::NavigateLeft
            ),
            KeyScope::Help => matches!(
                event,
                E::Close
                    | E::NavigateLeft
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::SelectDown
                    | E::SelectUp
            ),
            KeyScope::UserCommand => matches!(
                event,
                E::Close
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::SelectDown
                    | E::SelectUp
                    | E::PageDown
                    | E::PageUp
                    | E::HalfPageDown
                    | E::HalfPageUp
                    | E::GoToTop
                    | E::GoToBottom
                    | E::GoToParent
                    | E::GoToChild
                    | E::MarkToggle
                    | E::Refresh
                    | E::UserCommand(_)
            ),
            // Shell 只處理全域的 Confirm／Cancel，其他按鍵一律當文字輸入。
            KeyScope::Shell => false,
            KeyScope::ReleaseNotes => matches!(
                event,
                E::Close
                    | E::NavigateLeft
                    | E::NavigateDown
                    | E::NavigateUp
                    | E::SelectDown
                    | E::SelectUp
                    | E::PageDown
                    | E::PageUp
                    | E::HalfPageDown
                    | E::HalfPageUp
            ),
        }
    }
}

impl UserEvent {
    /// 不經 view 分派、由 app 層或狀態列提示攔截的事件（`App::handle_key`、
    /// `global_app_event`、`StatusLineState` 的各個 `handle_*_key`）。它們不屬於
    /// 任何 [`KeyScope`]，所以跟所有其他事件都衝突。
    ///
    /// `HelpToggle`、`GitHubToggle`、`CheckUpdate` 實際只在 browsing view
    /// （List／Detail／Refs）被攔，列為全域是保守做法、跟現況一致。
    /// `DetailPaneToggle`（related picker）不列：picker 只從 GitHub 介面開，
    /// GitHub 畫面本來就處理它。
    pub fn is_global(self) -> bool {
        matches!(
            self,
            UserEvent::ForceQuit
                | UserEvent::Quit
                | UserEvent::HelpToggle
                | UserEvent::GitHubToggle
                | UserEvent::CheckUpdate
                | UserEvent::Cancel
                | UserEvent::Confirm
        )
    }

    /// 這兩個事件能不能綁同一顆鍵。keybind 載入、`assign`、wizard 都只問這個。
    pub fn conflicts_with(self, other: UserEvent) -> bool {
        self != other
            && (self.is_global()
                || other.is_global()
                || KeyScope::ALL
                    .iter()
                    .any(|s| s.consumes(self) && s.consumes(other)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserEventWithCount {
    pub event: UserEvent,
    pub count: usize,
}

impl UserEventWithCount {
    pub fn new(event: UserEvent, count: usize) -> Self {
        Self {
            event,
            count: if count == 0 { 1 } else { count },
        }
    }

    pub fn from_event(event: UserEvent) -> Self {
        Self::new(event, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// watchdog 的容忍值不能掉到心跳週期附近，否則正常運行會被誤判成卡死 ——
    /// 而且是在沒有 panic 訊息的情況下被自己 `process::exit(0)`。`TICK_INTERVAL`
    /// 是 `pub const`，調它的人不會經過 `start_watchdog`。
    #[test]
    fn watchdog_stall_timeout_leaves_headroom_over_tick_interval() {
        assert!(
            WATCHDOG_STALL_TIMEOUT >= TICK_INTERVAL * 4,
            "心跳週期 {TICK_INTERVAL:?} 對 stall 門檻 {WATCHDOG_STALL_TIMEOUT:?} 來說太長"
        );
        assert!(WATCHDOG_INTERVAL < WATCHDOG_STALL_TIMEOUT);
    }

    // ── Receiver 滾輪合併 ──

    fn wheel(col: u16, row: u16, delta: i16) -> AppEvent {
        AppEvent::Wheel { col, row, delta }
    }

    fn wheel_receiver(events: Vec<AppEvent>) -> Receiver {
        let (tx, rx) = mpsc::channel();
        for e in events {
            tx.send(e).unwrap();
        }
        // tx 掉了之後 channel 清空會讓 `recv` 回 Quit，測試用它當結尾哨兵。
        Receiver::new(rx)
    }

    #[test]
    fn recv_sums_consecutive_wheel_events_at_the_same_position() {
        let rx = wheel_receiver(vec![wheel(3, 4, 1), wheel(3, 4, 1), wheel(3, 4, 1)]);
        assert!(matches!(
            rx.recv(),
            AppEvent::Wheel {
                col: 3,
                row: 4,
                delta: 3
            }
        ));
        assert!(matches!(rx.recv(), AppEvent::Quit));
    }

    #[test]
    fn recv_drops_a_batch_whose_directions_cancel_out() {
        let rx = wheel_receiver(vec![wheel(3, 4, 1), wheel(3, 4, -1)]);
        assert!(
            matches!(rx.recv(), AppEvent::Quit),
            "相消到 0 的滾輪不該送出"
        );
    }

    #[test]
    fn recv_keeps_other_events_in_order_after_a_wheel_batch() {
        let rx = wheel_receiver(vec![
            wheel(1, 1, -1),
            wheel(1, 1, -1),
            AppEvent::Tick,
            wheel(1, 1, 1),
        ]);
        assert!(matches!(rx.recv(), AppEvent::Wheel { delta: -2, .. }));
        assert!(
            matches!(rx.recv(), AppEvent::Tick),
            "夾在中間的事件不能被吞"
        );
        assert!(matches!(rx.recv(), AppEvent::Wheel { delta: 1, .. }));
    }

    #[test]
    fn recv_does_not_merge_wheel_events_at_different_positions() {
        let rx = wheel_receiver(vec![wheel(1, 1, 1), wheel(2, 2, 1)]);
        assert!(matches!(
            rx.recv(),
            AppEvent::Wheel {
                col: 1,
                row: 1,
                delta: 1
            }
        ));
        assert!(matches!(
            rx.recv(),
            AppEvent::Wheel {
                col: 2,
                row: 2,
                delta: 1
            }
        ));
    }

    // ── AutoFetchClock ──

    #[test]
    fn default_clock_has_no_deadline_and_no_baseline() {
        let clock = AutoFetchClock::default();
        assert_eq!(clock.remaining(), None);
        assert_eq!(clock.baseline(), None);
    }

    #[test]
    fn arm_only_touches_deadline() {
        let clock = AutoFetchClock::default();
        clock.set_baseline(Some("a".to_string()));
        clock.arm(Instant::now() + Duration::from_secs(100));
        assert_eq!(
            clock.baseline(),
            Some("a".to_string()),
            "arm 不該碰 baseline——這是它跟 begin_resync 的唯一差別"
        );
    }

    #[test]
    fn remaining_is_zero_once_deadline_has_passed() {
        // `saturating_duration_since`：deadline 設在呼叫當下，等函式回來時
        // 單調時鐘必然已經往前走，deadline 相對「現在」已經過期。
        let clock = AutoFetchClock::default();
        clock.arm(Instant::now());
        assert_eq!(clock.remaining(), Some(Duration::ZERO));
    }

    #[test]
    fn remaining_reflects_a_future_deadline() {
        let clock = AutoFetchClock::default();
        clock.arm(Instant::now() + Duration::from_secs(100));
        let remaining = clock.remaining().expect("剛 arm 過，不該是 None");
        assert!(
            remaining > Duration::from_secs(90) && remaining <= Duration::from_secs(100),
            "{remaining:?} 應該接近剛設定的 100 秒"
        );
    }

    #[test]
    fn begin_resync_sets_deadline_and_clears_baseline_and_returns_previous() {
        let clock = AutoFetchClock::default();
        clock.set_baseline(Some("a".to_string()));

        let previous = clock.begin_resync(Instant::now() + Duration::from_secs(100));
        assert_eq!(previous, Some("a".to_string()), "要拿到清空之前的舊值");
        assert_eq!(
            clock.baseline(),
            None,
            "resync 進行中用 None 表示暫無可信基準"
        );

        let remaining = clock.remaining().unwrap();
        assert!(remaining > Duration::from_secs(90), "deadline 要一起往後推");
    }

    #[test]
    fn set_baseline_overwrites_without_touching_deadline() {
        let clock = AutoFetchClock::default();
        let deadline = Instant::now() + Duration::from_secs(100);
        clock.arm(deadline);
        clock.set_baseline(Some("a".to_string()));

        clock.set_baseline(Some("b".to_string()));
        assert_eq!(clock.baseline(), Some("b".to_string()));

        // deadline 全程不受 set_baseline 影響。
        let remaining = clock.remaining().unwrap();
        assert!(remaining > Duration::from_secs(90));
    }

    // ── classify_git_dir_relative() ──

    /// 表格測試：git dir（或 common dir）底下每一類路徑各一列，直接照
    /// issue #120 的分類清單核對，不用真的建 worktree 或呼叫 git。
    #[test]
    fn classify_git_dir_relative_covers_every_category() {
        let cases: &[(&str, Option<Scope>)] = &[
            ("", Some(Scope::Full)), // git dir 本身
            ("HEAD", Some(Scope::Full)),
            ("packed-refs", Some(Scope::Full)),
            ("shallow", Some(Scope::Full)),
            ("reftable/0x1.ref", Some(Scope::Full)),
            ("refs/heads/main", Some(Scope::Full)),
            ("refs/remotes/origin/main", Some(Scope::Full)),
            ("refs/tags/v1", Some(Scope::Full)),
            ("refs/replace/abc", Some(Scope::Full)),
            ("refs/stash", Some(Scope::Full)), // 是檔案，不是目錄
            ("refs/prefetch/abc", None),       // `git maintenance` 每小時寫的
            ("refs", None),                    // 目錄本身；內容變化會另外觸發帶路徑的事件
            ("logs/refs/stash", Some(Scope::Full)),
            ("logs/HEAD", None),
            ("logs/refs/heads/main", None),
            ("logs", None),
            ("index", Some(Scope::WorkingTree)),
            ("info/exclude", Some(Scope::WorkingTree)),
            ("sharedindex.abc123", Some(Scope::WorkingTree)),
            ("objects/ab/cdef0123", None),
            ("worktrees/other/HEAD", None),
            ("hooks/pre-commit", None),
            ("rebase-merge/head-name", None),
            ("rebase-apply/patch", None),
            ("sequencer/todo", None),
            ("fsmonitor--daemon/cookies/xyz", None),
            ("fsmonitor--daemon.ipc", None),
            ("gc.pid", None),
            ("gc.log", None),
            ("lfs/objects/ab", None),
            ("modules/sub/HEAD", None),
            ("FETCH_HEAD", None),
            ("ORIG_HEAD", None),
            (".COMMIT_EDITMSG.swp", None), // vim 交換檔
            ("COMMIT_EDITMSG", None),
            ("MERGE_MSG", None),
            ("some-unknown-future-file", Some(Scope::Full)), // 未知路徑保守當 Full
        ];

        for (rel, expected) in cases {
            assert_eq!(
                classify_git_dir_relative(Path::new(rel)),
                *expected,
                "rel = {rel:?}"
            );
        }
    }

    // ── classify_event() ──

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    fn any_event(path: PathBuf) -> notify_debouncer_mini::DebouncedEvent {
        notify_debouncer_mini::DebouncedEvent::new(
            path,
            notify_debouncer_mini::DebouncedEventKind::Any,
        )
    }

    /// 主 worktree（`toplevel`／`git_dir`／`common_dir` 三者相同）＋兩個
    /// linked worktree 的假目錄樹，覆蓋 `classify_event` 依序比對三個根
    /// 目錄、以及 `worktrees/**` 只濾掉「別人」的規則。不呼叫真的 git，
    /// `GitDirs` 直接建構。
    struct Fixture {
        _root: tempfile::TempDir,
        main: GitDirs,
        linked: GitDirs,
    }

    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        // 先 canonicalize 根目錄：macOS 的 tempdir 路徑（`/var/folders/...`）
        // 本身可能含 symlink component，事後每個子路徑就不用再各自處理。
        let base = root.path().canonicalize().unwrap();

        let toplevel = base.join("repo");
        let common_dir = toplevel.join(".git");
        std::fs::create_dir_all(&common_dir).unwrap();

        let linked_toplevel = base.join("linked");
        let linked_git_dir = common_dir.join("worktrees").join("linked");
        std::fs::create_dir_all(&linked_toplevel).unwrap();
        std::fs::create_dir_all(&linked_git_dir).unwrap();
        // 另一個 linked worktree，只用來確認「別人的」worktrees/<name>/
        // 會被主 worktree 濾掉。
        std::fs::create_dir_all(common_dir.join("worktrees").join("other")).unwrap();

        Fixture {
            _root: root,
            main: GitDirs {
                toplevel: toplevel.clone(),
                git_dir: common_dir.clone(),
                common_dir: common_dir.clone(),
            },
            linked: GitDirs {
                toplevel: linked_toplevel,
                git_dir: linked_git_dir,
                common_dir,
            },
        }
    }

    /// linked worktree 自己的 `HEAD`（在它自己的 `git_dir` 底下）要能正常
    /// 觸發 Full，不能被下面那條「別人的 worktrees/HEAD 忽略」規則誤傷。
    #[test]
    fn classify_event_own_linked_worktree_head_is_full() {
        let f = fixture();
        let path = f.linked.git_dir.join("HEAD");
        touch(&path);
        assert_eq!(
            classify_event(&any_event(path), &f.linked, &FxHashSet::default()),
            Some(Scope::Full)
        );
    }

    /// 從主 worktree 看，另一個 linked worktree 的私有 `HEAD` 要被忽略——
    /// 這條路徑落在 `common_dir/worktrees/<name>/` 底下，跟自己的狀態無關。
    #[test]
    fn classify_event_other_worktree_head_is_ignored_from_main() {
        let f = fixture();
        let path = f
            .main
            .common_dir
            .join("worktrees")
            .join("linked")
            .join("HEAD");
        touch(&path);
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            None
        );
    }

    #[test]
    fn classify_event_mailmap_is_full() {
        let f = fixture();
        let path = f.main.toplevel.join(".mailmap");
        touch(&path);
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            Some(Scope::Full)
        );
    }

    #[test]
    fn classify_event_toplevel_itself_is_full() {
        let f = fixture();
        assert_eq!(
            classify_event(
                &any_event(f.main.toplevel.clone()),
                &f.main,
                &FxHashSet::default()
            ),
            Some(Scope::Full)
        );
    }

    #[test]
    fn classify_event_ordinary_working_tree_file_is_working_tree() {
        let f = fixture();
        let path = f.main.toplevel.join("src").join("main.rs");
        touch(&path);
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            Some(Scope::WorkingTree)
        );
    }

    /// `.gitignore` 收集到的名稱片段——不管出現在路徑的哪一層——都要濾掉，
    /// 避免 build 產生子目錄時引發 Full 風暴。
    #[test]
    fn classify_event_ignored_component_is_ignored() {
        let f = fixture();
        let path = f.main.toplevel.join("target").join("debug").join("x");
        touch(&path);
        let mut ignored = FxHashSet::default();
        ignored.insert("target".to_string());
        assert_eq!(classify_event(&any_event(path), &f.main, &ignored), None);
    }

    /// `.lock` 副檔名在 canonicalize 之前就被濾掉，檔案不必真的存在。
    #[test]
    fn classify_event_lock_extension_is_ignored_without_touching_disk() {
        let f = fixture();
        let path = f.main.toplevel.join("index.lock");
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            None
        );
    }

    /// macOS HFS+ 上 tar／cp 產生的 AppleDouble 檔案。
    #[test]
    fn classify_event_appledouble_file_is_ignored() {
        let f = fixture();
        let path = f.main.toplevel.join("._foo");
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            None
        );
    }

    /// 開了 `core.fsmonitor` 的 repo（Scalar 在 macOS 預設開）每次
    /// `git status` 都會在這裡建檔——歸類成 Full 就會變成
    /// 「Full → status → cookie → Full」的無窮迴圈，必須是忽略。
    #[test]
    fn classify_event_fsmonitor_cookie_is_ignored() {
        let f = fixture();
        let path = f
            .main
            .git_dir
            .join("fsmonitor--daemon")
            .join("cookies")
            .join("abc");
        touch(&path);
        assert_eq!(
            classify_event(&any_event(path), &f.main, &FxHashSet::default()),
            None
        );
    }

    #[test]
    fn test_user_event_with_count_new() {
        let event = UserEventWithCount::new(UserEvent::NavigateUp, 5);
        assert_eq!(event.event, UserEvent::NavigateUp);
        assert_eq!(event.count, 5);
    }

    #[test]
    fn test_user_event_with_count_new_zero_count() {
        let event = UserEventWithCount::new(UserEvent::NavigateDown, 0);
        assert_eq!(event.event, UserEvent::NavigateDown);
        assert_eq!(event.count, 1); // 0 應該被轉成 1
    }

    #[test]
    fn test_user_event_with_count_from_event() {
        let event = UserEventWithCount::from_event(UserEvent::NavigateLeft);
        assert_eq!(event.event, UserEvent::NavigateLeft);
        assert_eq!(event.count, 1);
    }

    #[test]
    fn test_user_event_with_count_equality() {
        let event1 = UserEventWithCount::new(UserEvent::ScrollUp, 3);
        let event2 = UserEventWithCount::new(UserEvent::ScrollUp, 3);
        let event3 = UserEventWithCount::new(UserEvent::ScrollDown, 3);

        assert_eq!(event1, event2);
        assert_ne!(event1, event3);
    }

    /// `config_name()` 與 `Deserialize` 必須互為反向。少了這個測試，兩份對照
    /// 表就會各自漂移 —— 而它們正是「config 檔怎麼寫」的唯一說明。
    #[test]
    fn config_name_round_trips_through_deserialize() {
        // 沒有 Iterator 可列舉，所以逐一列出。漏掉任何一個，
        // `config_name` 的窮盡 match 也不會提醒 —— 但 all_events 至少
        // 讓遺漏集中在一處。
        let all_events = [
            UserEvent::ForceQuit,
            UserEvent::Quit,
            UserEvent::HelpToggle,
            UserEvent::Cancel,
            UserEvent::Close,
            UserEvent::NavigateUp,
            UserEvent::NavigateDown,
            UserEvent::NavigateRight,
            UserEvent::NavigateLeft,
            UserEvent::SelectUp,
            UserEvent::SelectDown,
            UserEvent::GoToTop,
            UserEvent::GoToBottom,
            UserEvent::GoToParent,
            UserEvent::GoToChild,
            UserEvent::GoToHead,
            UserEvent::ScrollUp,
            UserEvent::ScrollDown,
            UserEvent::PageUp,
            UserEvent::PageDown,
            UserEvent::HalfPageUp,
            UserEvent::HalfPageDown,
            UserEvent::GoToNext,
            UserEvent::GoToPrevious,
            UserEvent::Confirm,
            UserEvent::RefList,
            UserEvent::RefListPrev,
            UserEvent::Search,
            UserEvent::Filter,
            UserEvent::AuthorFilter,
            UserEvent::UserCommand(1),
            UserEvent::UserCommand(42),
            UserEvent::IgnoreCaseToggle,
            UserEvent::FuzzyToggle,
            UserEvent::TargetToggle,
            UserEvent::MarkToggle,
            UserEvent::Refresh,
            UserEvent::ShortCopy,
            UserEvent::FullCopy,
            UserEvent::BranchCopy,
            UserEvent::FullBranchCopy,
            UserEvent::TagCopy,
            UserEvent::CreateTag,
            UserEvent::DeleteTag,
            UserEvent::DeleteRef,
            UserEvent::RemoteRefsToggle,
            UserEvent::CondensedToggle,
            UserEvent::GitHubToggle,
            UserEvent::TaskListToggle,
            UserEvent::DetailPaneToggle,
            UserEvent::Fetch,
            UserEvent::Pull,
            UserEvent::Push,
            UserEvent::OpenRepoWeb,
            UserEvent::Checkout,
            UserEvent::MergePr,
            UserEvent::ToggleIssueState,
            UserEvent::TogglePrDraft,
            UserEvent::CiRerun,
            UserEvent::ToggleCommitLog,
            UserEvent::ToggleLabelMode,
            UserEvent::CheckUpdate,
        ];

        for event in all_events {
            let name = event
                .config_name()
                .unwrap_or_else(|| panic!("{event:?} 沒有 config 名稱"));
            let line = format!("{name} = [\"a\"]");
            let parsed: std::collections::HashMap<UserEvent, Vec<String>> = toml::from_str(&line)
                .unwrap_or_else(|e| panic!("{event:?} 的名稱 {name:?} 無法反向解析: {e}"));
            assert!(
                parsed.contains_key(&event),
                "{name:?} 解析回了不同的事件: {parsed:?}"
            );
        }

        assert_eq!(UserEvent::Unknown.config_name(), None);
    }
}
