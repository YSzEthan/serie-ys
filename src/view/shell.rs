use std::{
    path::PathBuf,
    process::Child,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
    thread,
};

use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyEventKind},
    layout::{Constraint, Layout, Position, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Padding, Paragraph},
    Frame,
};
use rust_i18n::t;
use tui_input::{backend::crossterm::EventHandler, Input};

use crate::{
    app::{external_command_parameters, AppContext},
    config::CursorType,
    event::{AppEvent, Sender, UserEvent, UserEventWithCount},
    external::{exec_shell_command, expand_shell_command_line},
    git::{Commit, CommitHash, Ref},
    view::{ansi_output_to_lines, RefreshViewContext, ShellRefreshViewContext, View},
    widget::{
        output_pane::{OutputPane, OutputPaneState},
        split_at_width,
    },
};

/// 輸出面板固定高度——沒有開 `ui.pane_height.shell` 設定，這是沒人要求過
/// 的旋鈕，有人抱怨再加。
pub(crate) const OUTPUT_PANE_HEIGHT: u16 = 20;

/// 顯示層的行數上限——記憶體層的上限是 `external::MAX_OUTPUT_BYTES`
/// （讀取階段就接住，不是等字串已經進了記憶體才 truncate）；這裡單純是
/// 避免幾萬行塞進 `OutputPane` 拖慢渲染。
const MAX_OUTPUT_LINES: usize = 50_000;

/// `render()` 與 `{{area_height}}` marker 的面積算式共用同一個來源——分開寫
/// 兩份曾經漂移過（marker 那份忘了扣輸入列吃掉的那一行，短終端下算多 1）。
/// 回傳的是輸出面板的 *外框* 高度；扣掉 `OutputPane` 自己的上邊框才是內容
/// 可用列數，呼叫端各自處理（`render()` 把它原樣交給 widget，widget 內部
/// 自己扣；marker 算式要自己扣一次）。
pub(crate) fn output_pane_height(area_height: u16) -> u16 {
    OUTPUT_PANE_HEIGHT.min(area_height.saturating_sub(2))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellAction {
    Run,
    Close,
    HistPrev,
    HistNext,
    ScrollUp,
    ScrollDown,
    Text,
}

/// 預設鍵位把 `j k h l i m . q r c b v t d o g u f p x z y n` 幾乎整片
/// 字母佔走了，命令列必須能完整打出 `git`、`branch`。只有 Up/Down/PageUp/
/// PageDown 這四個是不可設定的原始鍵——因為 `j`/`k` 必須留給文字輸入，沒有
/// `UserEvent` 可以綁。Confirm／Cancel 仍走可設定的 `UserEvent`，但要排除
/// `y`/`n`：兩者的預設綁定含這兩個字元，比照 `CreateTagView` 讓它們在文字
/// 欄位裡維持文字語意。
fn resolve(event: UserEvent, key: KeyEvent) -> ShellAction {
    match key.code {
        KeyCode::Up => ShellAction::HistPrev,
        KeyCode::Down => ShellAction::HistNext,
        KeyCode::PageUp => ShellAction::ScrollUp,
        KeyCode::PageDown => ShellAction::ScrollDown,
        _ => match event {
            UserEvent::Confirm if key.code != KeyCode::Char('y') => ShellAction::Run,
            UserEvent::Cancel if key.code != KeyCode::Char('n') => ShellAction::Close,
            _ => ShellAction::Text,
        },
    }
}

/// GitHub view 的 shell 專用 marker：選取中的 issue／PR 編號。
const GITHUB_NUMBER_MARKER: &str = "{{number}}";

/// marker 代入的對象，開啟 shell 當下固定下來。不在執行時才回頭讀 `before`：
/// shell 開著時背景資料仍會更新，選取可能換成別的項目，
/// `gh pr close {{number}}` 就打錯對象。
#[derive(Debug)]
pub enum ShellTarget {
    /// 從 commit 列表／Detail 開啟。
    Commit {
        /// `None` = 目前選取的是 Working changes（virtual row），沒有真正的
        /// commit 可以代入 `{{target_hash}}` 系列 marker——`expand()` 只在指令
        /// 真的含這些 marker 時才報錯，不含（`git status` 這類）照跑。
        commit: Option<Box<Commit>>,
        refs: Vec<Ref>,
        /// 開啟 shell 當下標記的 commit，給 `{{marked_hash}}` 用。
        marked_commit_hash: Option<CommitHash>,
    },
    /// 從 GitHub view 開啟。`None` = 沒有選到 issue／PR（Branches 分頁、
    /// 搜尋零筆、清單還沒載入）。
    GitHub { number: Option<u64> },
}

#[derive(Debug)]
pub struct ShellView<'a> {
    before: View<'a>,
    target: ShellTarget,
    /// `{{area_width}}`／`{{area_height}}` marker 展開用的尺寸——每次
    /// `render()` 都會用當下的即時 `area` 覆寫，不是開啟命令列當下算好
    /// 存住的快照。這樣終端機 resize、或這個 view 因為 repo 變動被重建
    /// （見 `take_refresh_context`）都不會讓 marker 展開成過期的值。
    /// 第一次 render 必定早於任何按鍵（事件迴圈是先 draw 再 recv），
    /// `run()` 讀到的一定是對的。
    area_width: u16,
    area_height: u16,
    repo_path: PathBuf,

    input: Input,
    history: Vec<String>,
    /// `None` = 目前在編輯新指令（不在瀏覽歷史）。
    history_index: Option<usize>,

    output_lines: Vec<Line<'static>>,
    output_pane_state: OutputPaneState,
    /// 上一幀輸出 pane 的範圍，滾輪判斷指標在不在上面用。沒顯示輸出時
    /// Layout 算出來的高度是 0，不會命中。
    output_area: Rect,
    /// `Some` = 指令在背景執行緒跑，`try_recv` 拿得到結果就轉成 `None`。
    /// 這個欄位本身就是「執行中」旗標，不需要額外的 generation 計數——
    /// `ShellView` 被 drop（例如使用者中途按 Esc）時 `Receiver` 跟著被
    /// drop，背景 thread 的 `send` 會回 `Err`，舊結果自動失去去處。
    rx: Option<mpsc::Receiver<Vec<Line<'static>>>>,
    /// 背景 thread 目前跑的 child process——`Drop` 用它在使用者中途關閉
    /// （Esc）或整個 app 結束時砍掉還在跑的指令，不留孤兒程序握著 pipe
    /// （`git push` 卡認證、寫錯的無窮迴圈都會走到這裡）。每次 `run()`
    /// 重用同一個 `Arc`，不是每次重建——`rx.is_some()` 已經擋掉了重疊執行，
    /// 同一時間至多一個 child。
    child: Arc<Mutex<Option<Child>>>,

    ctx: Rc<AppContext>,
    tx: Sender,
}

impl<'a> ShellView<'a> {
    pub fn new(
        before: View<'a>,
        target: ShellTarget,
        repo_path: PathBuf,
        ctx: Rc<AppContext>,
        tx: Sender,
    ) -> ShellView<'a> {
        ShellView {
            before,
            target,
            // 第一次 `render()` 會在任何按鍵之前把這兩個補成真的值，見上面
            // 欄位的文件註解。
            area_width: 0,
            area_height: 0,
            repo_path,
            input: Input::default(),
            history: Vec::new(),
            history_index: None,
            output_lines: Vec::new(),
            output_pane_state: OutputPaneState::default(),
            output_area: Rect::default(),
            rx: None,
            child: Arc::new(Mutex::new(None)),
            ctx,
            tx,
        }
    }

    pub fn take_before_view(&mut self) -> View<'a> {
        std::mem::take(&mut self.before)
    }

    /// 滑鼠滾輪：只捲輸出 pane；上方的 commit 列表／Detail 不動作。
    pub fn wheel(&mut self, col: u16, row: u16, lines: isize) {
        if self.output_area.contains(Position::new(col, row)) {
            self.output_pane_state.scroll_by(lines);
        }
    }

    pub(super) fn before_view_mut(&mut self) -> &mut View<'a> {
        &mut self.before
    }

    /// 下面四個方法單純委派給 `before`——`ShellView::render` 畫的就是
    /// `before`，跑馬燈與 graph clear 的旗標／狀態也活在它身上，見
    /// `View::marquee_id` 等呼叫端的文件註解。
    pub fn marquee_id(&self) -> Option<std::sync::Arc<str>> {
        self.before.marquee_id()
    }

    pub fn marquee_needed(&self) -> bool {
        self.before.marquee_needed()
    }

    pub fn take_graph_clear(&mut self) -> bool {
        self.before.take_graph_clear()
    }

    pub fn request_graph_clear(&mut self) {
        self.before.request_graph_clear();
    }

    /// 現在能不能換資料——指令沒在跑（`rx.is_none()`），且底下的 view 本身
    /// 能換（GitHub view 沒有 `RefreshViewContext`，不能）。指令執行中
    /// 換資料會讓正在跑的背景 thread 的 `Receiver` 被連帶丟掉，見
    /// `poll_output` 對過期喚醒的處理；`App::try_swap()` 每輪都會問一次，
    /// 指令跑完的下一輪自然就能換，不需要另外記一個「欠一次重載」的旗標。
    pub fn can_swap(&self) -> bool {
        self.rx.is_none() && self.before.can_swap()
    }

    /// 換資料時呼叫，把 `ShellView` 的狀態搬進 `RefreshViewContext::Shell`，
    /// 供 `App::apply_carry` 重建後還原。`can_swap()` 是這個函式唯一的
    /// 前提，`App::try_swap()` 已經先檢查過，這裡不重複判斷。
    ///
    /// 不搬 `rx`／`child`——呼叫這裡的前提就是它們已經是 `None`。
    pub fn take_refresh_context(&mut self) -> Option<RefreshViewContext> {
        let mut context = self.before.take_refresh_context()?;
        context.shell = Some(Box::new(ShellRefreshViewContext {
            input: std::mem::take(&mut self.input),
            history: std::mem::take(&mut self.history),
            history_index: self.history_index,
            output_lines: std::mem::take(&mut self.output_lines),
            output_offset: self.output_pane_state.offset(),
        }));
        Some(context)
    }

    /// `App::apply_carry` 在 Shell 重建之後呼叫，把
    /// `take_refresh_context()` 搬走的狀態塞回新的 `ShellView`。
    pub fn restore_state(&mut self, shell: ShellRefreshViewContext) {
        self.input = shell.input;
        self.history = shell.history;
        self.history_index = shell.history_index;
        self.output_lines = shell.output_lines;
        let line_count = self.output_lines.len();
        self.output_pane_state
            .scroll_to(shell.output_offset, line_count);
    }

    /// 換一批輸出並貼底——一般終端機的行為是新輸出進來就停在最後一行，
    /// 不是頂端。`select_last()` 只設 `offset = usize::MAX`，實際夾值要
    /// 等下一次 `render()`（`OutputPane::render` 先算 `height` 再
    /// `clamp`）；這裡不需要提前知道可用行數。
    fn set_output(&mut self, lines: Vec<Line<'static>>) {
        self.output_lines = lines;
        self.output_pane_state.select_last();
    }

    /// `AppEvent::ShellOutputReady` 抵達時呼叫。過期的喚醒（例如指令還沒
    /// 跑完使用者就關掉、又重開了一個新的 ShellView）打到新 view 的空
    /// `rx`，`try_recv` 拿不到東西，什麼都不做——正確地什麼都不做。
    pub fn poll_output(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(lines) => {
                self.set_output(lines);
                self.rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            // 背景 thread panic 或提早結束、沒送出結果就掛了——沒有結果可
            // 拿，但「執行中」這個狀態不能繼續卡著：不清掉的話 `run()`
            // 會永遠在 `rx.is_some()` 那條早退，使用者只能關掉命令列重開。
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
            }
        }
    }

    pub fn handle_event(&mut self, event_with_count: UserEventWithCount, key: KeyEvent) {
        // Windows 上釋放 key 也會送事件；不濾掉的話 Enter 一次按壓
        // 會觸發兩次執行。
        if key.kind != KeyEventKind::Press {
            return;
        }

        match resolve(event_with_count.event, key) {
            ShellAction::Run => self.run(),
            ShellAction::Close => self.tx.send(AppEvent::CloseShell),
            ShellAction::HistPrev => self.history_prev(),
            ShellAction::HistNext => self.history_next(),
            ShellAction::ScrollUp => self.output_pane_state.scroll_page_up(),
            ShellAction::ScrollDown => self.output_pane_state.scroll_page_down(),
            ShellAction::Text => {
                self.input
                    .handle_event(&ratatui::crossterm::event::Event::Key(key));
            }
        }
    }

    fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let idx = match self.history_index {
            None => self.history.len() - 1,
            Some(i) => i.saturating_sub(1),
        };
        self.history_index = Some(idx);
        self.input = Input::new(self.history[idx].clone());
    }

    fn history_next(&mut self) {
        match self.history_index {
            None => {}
            Some(i) if i + 1 < self.history.len() => {
                self.history_index = Some(i + 1);
                self.input = Input::new(self.history[i + 1].clone());
            }
            Some(_) => {
                self.history_index = None;
                self.input.reset();
            }
        }
    }

    fn run(&mut self) {
        // 執行中拒收新命令——`rx` 本身就是「執行中」旗標。
        if self.rx.is_some() {
            return;
        }
        let value = self.input.value().trim().to_string();
        if value.is_empty() {
            return;
        }

        // 輸出面板從無到有才要清：不論等下執行成功或參數展開失敗顯示錯誤，
        // before_area（含圖表）都會被壓縮，不清會留殘影（跟 `app::open_shell`
        // 第一次壓縮同一個道理）；面板已經開著時版面不變，不必再清一次。
        if self.output_lines.is_empty() {
            self.request_graph_clear();
        }

        let expanded = match self.expand(&value) {
            Ok(s) => s,
            Err(err) => {
                self.set_output(vec![Line::styled(
                    err,
                    Style::default().fg(self.ctx.color_theme.status_error_fg),
                )]);
                return;
            }
        };

        self.input.reset();
        self.history.push(value);
        self.history_index = None;

        let (result_tx, result_rx) = mpsc::channel();
        self.rx = Some(result_rx);

        let repo_path = self.repo_path.clone();
        let tab_width = self.ctx.core_config.user_command.tab_width;
        let shell = self.ctx.shell_command.clone();
        let child = self.child.clone();
        let app_tx = self.tx.clone();
        thread::spawn(move || {
            let output =
                exec_shell_command(&expanded, &repo_path, &shell, &child).unwrap_or_else(|e| e);
            let mut lines =
                ansi_output_to_lines(output, tab_width).unwrap_or_else(|e| vec![Line::raw(e)]);
            if lines.len() > MAX_OUTPUT_LINES {
                lines.truncate(MAX_OUTPUT_LINES);
                lines.push(Line::raw(
                    t!("view.shell.truncated", max = MAX_OUTPUT_LINES).into_owned(),
                ));
            }
            // ShellView 若已經被關掉／換掉，這裡的 rx 早就 drop 了，
            // send 會回 Err——靜靜丟棄過期結果就是正確行為。
            let _ = result_tx.send(lines);
            app_tx.send(AppEvent::ShellOutputReady);
        });
    }

    /// 把指令裡的 marker 換成實際值。
    fn expand(&self, value: &str) -> Result<String, String> {
        let (command, params) = match &self.target {
            ShellTarget::Commit {
                commit,
                refs,
                marked_commit_hash,
            } => {
                let params = commit.as_deref().map(|commit| {
                    external_command_parameters(
                        &[],
                        commit,
                        refs,
                        marked_commit_hash.as_ref(),
                        self.area_width,
                        self.area_height,
                    )
                });
                (value.to_string(), params)
            }
            ShellTarget::GitHub { number } => {
                let command = match number {
                    // 純數字，不需要 shell quote。
                    Some(n) => value.replace(GITHUB_NUMBER_MARKER, &n.to_string()),
                    None if value.contains(GITHUB_NUMBER_MARKER) => {
                        return Err(t!("view.shell.no_number").into_owned());
                    }
                    None => value.to_string(),
                };
                (command, None)
            }
        };
        expand_shell_command_line(&command, params.as_ref(), self.area_width, self.area_height)
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect, marquee_frame: u64) {
        // `{{area_width}}`／`{{area_height}}` marker 用的尺寸——用當下即時
        // `area` 更新，見欄位文件註解。算式必須跟下面的 `output_height`
        // 各自獨立算一次：`output_height` 在 `show_output == false`
        // 時是 0，重用同一個 local 會讓第一個指令的 `{{area_height}}`
        // 展開成 0。
        self.area_width = area.width.saturating_sub(4); // 扣掉左右 padding
        self.area_height = output_pane_height(area.height).saturating_sub(1); // 扣掉上邊框

        let running = self.rx.is_some();
        let show_output = running || !self.output_lines.is_empty();
        let output_height = if show_output {
            output_pane_height(area.height)
        } else {
            0
        };

        // Length(2)：一列 TOP 邊框當分隔線 + 一列輸入內容，跟 `status_line`
        // 自己那一列（app.rs 的 `[Min(0), Length(2)]`）同一個形狀。
        let [before_area, input_area, output_area] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(2),
            Constraint::Length(output_height),
        ])
        .areas(area);

        self.output_area = output_area;
        self.before.render(f, before_area, marquee_frame);
        self.render_input(f, input_area, running);

        if show_output {
            let output_pane = OutputPane::new(&self.output_lines, self.ctx.clone());
            f.render_stateful_widget(output_pane, output_area, &mut self.output_pane_state);
        }
    }

    fn render_input(&mut self, f: &mut Frame, area: Rect, running: bool) {
        let block = Block::default()
            .borders(Borders::TOP)
            .style(Style::default().fg(self.ctx.color_theme.divider_fg))
            .padding(Padding::horizontal(1));
        let inner = block.inner(area);

        // 帶上編號：終端矮到 GitHub 列表擠不出選取列時，仍看得到指令會打到誰。
        // 窄到帶編號就沒有輸入欄位時退回不帶編號。顯示寬度不能用 `len()`：
        // 那是 UTF-8 byte 數。
        let numbered = match self.target {
            ShellTarget::GitHub { number: Some(n) } => Some(format!("\u{f120} #{n} $ ")),
            _ => None,
        };
        let prompt = numbered
            .filter(|p| Span::raw(p.as_str()).width() < usize::from(inner.width))
            .unwrap_or_else(|| "\u{f120} $ ".to_string());
        let prompt_width = Span::raw(prompt.as_str()).width() as u16;

        let inner_width = inner.width.saturating_sub(prompt_width).max(1) as usize;
        // `visual_scroll` 回傳的是顯示寬度（tui-input 用 UnicodeWidthChar 累加），
        // 不是 byte offset——直接拿去切 `&value()[scroll..]` 在中文輸入下會切在
        // char 中間、當場 panic。`split_at_width` 就是用同一套寬度計算找 char
        // 邊界，兩者的 unit 對得上。
        let scroll = self.input.visual_scroll(inner_width);
        let (_, visible) = split_at_width(self.input.value(), scroll);

        let mut spans = vec![Span::raw(prompt), Span::raw(visible)];
        if running {
            spans.push(Span::styled(
                t!("view.shell.running"),
                Style::default().fg(self.ctx.color_theme.status_input_transient_fg),
            ));
        }

        let paragraph = Paragraph::new(Line::from(spans))
            .style(Style::default().fg(self.ctx.color_theme.fg))
            .block(block);
        f.render_widget(paragraph, area);

        if !running {
            let x = inner.x + prompt_width + (self.input.visual_cursor() - scroll) as u16;
            let y = inner.y;
            match &self.ctx.ui_config.cursor_type {
                CursorType::Native => f.set_cursor_position((x, y)),
                CursorType::Virtual(cursor) => {
                    let style = Style::default().fg(self.ctx.color_theme.virtual_cursor_fg);
                    f.buffer_mut().set_string(x, y, cursor, style);
                }
            }
        }
    }
}

impl Drop for ShellView<'_> {
    /// 使用者按 Esc 關閉（`before` 被 `take_before_view` 取出後，`self.view`
    /// 被換成別的 view，這個 `Box<ShellView>` 就掉了）、整個 App 結束、或
    /// 換資料重建（`take_refresh_context` 之後舊 `App` 被 `lib.rs` drop，
    /// 見 `App::into_parts`）時都會經過這裡。
    ///
    /// 換資料這條路徑不會誤砍還在跑的指令：`can_swap()`／`take_refresh_context()`
    /// 只在 `rx.is_none()` 時才會允許換資料，而 `rx` 變成 `None` 唯一的
    /// 來源是 `poll_output()`，它只在背景 thread 已經把結果送回來（或提早
    /// disconnect）之後才設。指令仍在跑時 `rx` 是 `Some`，`can_swap()`
    /// 回 `false`，不會觸發重建，這個 `Drop` 也就不會被呼叫到。
    ///
    /// 指令本身結束後才會走到這裡：還在跑的指令（`git push` 卡認證、寫錯
    /// 的無窮迴圈）不會變成孤兒程序繼續握著 pipe。
    fn drop(&mut self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{backend::TestBackend, Terminal};

    use super::*;

    fn shell_with(target: ShellTarget) -> ShellView<'static> {
        let (tx, _rx) = Sender::channel_for_test();
        let ctx = AppContext::for_test();
        ShellView::new(View::Default, target, PathBuf::new(), ctx, tx)
    }

    #[test]
    fn number_marker_expands_to_the_number_captured_at_open() {
        let view = shell_with(ShellTarget::GitHub { number: Some(278) });
        assert_eq!(
            view.expand("gh pr view {{number}} && echo {{number}}"),
            Ok("gh pr view 278 && echo 278".to_string())
        );
    }

    #[test]
    fn number_marker_without_a_selection_is_an_error_but_plain_commands_run() {
        let view = shell_with(ShellTarget::GitHub { number: None });
        assert!(view.expand("gh pr close {{number}}").is_err());
        assert_eq!(view.expand("git status"), Ok("git status".to_string()));
    }

    #[test]
    fn number_marker_is_left_alone_in_the_commit_shell() {
        let view = shell_with(ShellTarget::Commit {
            commit: None,
            refs: Vec::new(),
            marked_commit_hash: None,
        });
        assert_eq!(
            view.expand("echo {{number}}"),
            Ok("echo {{number}}".to_string())
        );
    }

    #[test]
    fn prompt_shows_the_number_and_the_cursor_follows_it() {
        let mut view = shell_with(ShellTarget::GitHub { number: Some(278) });
        view.input = Input::new("中文".to_string());
        let mut terminal = Terminal::new(TestBackend::new(40, 6)).unwrap();
        terminal.draw(|f| view.render(f, f.area(), 0)).unwrap();

        let buffer = terminal.backend().buffer();
        // 倒數第二列是分隔線，最後一列是輸入列（沒有輸出面板）
        let row: String = (0..40).map(|x| buffer[(x, 5)].symbol()).collect();
        assert!(row.contains("#278 $ "), "{row}");
        // 左 padding 1 + prompt 寬 9 + 兩個全形字 4
        terminal.backend_mut().assert_cursor_position((14, 5));
    }

    #[test]
    fn narrow_prompt_drops_the_number_to_keep_room_for_input() {
        let mut view = shell_with(ShellTarget::GitHub { number: Some(278) });
        let mut terminal = Terminal::new(TestBackend::new(10, 6)).unwrap();
        terminal.draw(|f| view.render(f, f.area(), 0)).unwrap();

        let buffer = terminal.backend().buffer();
        let row: String = (0..10).map(|x| buffer[(x, 5)].symbol()).collect();
        assert!(!row.contains("#278"), "{row}");
        // 左 padding 1 + 不帶編號的 prompt 寬 4
        terminal.backend_mut().assert_cursor_position((5, 5));
    }
}
