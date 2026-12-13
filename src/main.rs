mod app;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use app::App;
use playrust::progress::Progress;
use playrust::{LESSONS_DIR, load_lessons, run_code};
use ratatui::DefaultTerminal;
use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{self, Event, KeyEvent, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};

/// 진행 기록이 바뀔 때마다 바로 파일에 쓴다 (터미널이 닫혀 끝나도 남게).
/// 쓰기에 실패하면 같은 내용으로 다시 쓰지 않고 오류는 종료 후에 알린다
struct Recorder {
    path: Option<PathBuf>,
    saved: Option<Progress>,
    error: Option<String>,
}

impl Recorder {
    fn record(&mut self, progress: Progress) {
        let Some(path) = &self.path else {
            return;
        };
        if self.saved.as_ref() == Some(&progress) {
            return;
        }
        if let Err(e) = progress.save(path) {
            self.error = Some(e);
        }
        self.saved = Some(progress);
    }
}

fn run(terminal: &mut DefaultTerminal, app: &mut App, recorder: &mut Recorder) -> io::Result<()> {
    let mut cursor = SetCursorStyle::DefaultUserShape;
    // 밀린 ↑/↓ 를 묶어 처리하다 만난 다른 키 (화면을 그린 뒤에 처리한다)
    let mut held: Option<KeyEvent> = None;
    while !app.quitting() {
        // 로고 애니메이션으로 자주 다시 그려도 커서가 깜빡이거나 반쯤 그린 화면이 보이지 않게
        // 한 프레임을 한 번에 보인다 (지원하지 않는 터미널은 무시한다)
        execute!(terminal.backend_mut(), BeginSynchronizedUpdate)?;
        terminal.draw(|frame| app::ui(frame, app))?;
        execute!(terminal.backend_mut(), EndSynchronizedUpdate)?;
        // vim 처럼 Normal 은 블록, Insert 는 막대 커서
        if app.cursor_style() != cursor {
            cursor = app.cursor_style();
            execute!(terminal.backend_mut(), cursor)?;
        }
        // 실행은 "Running…" 을 그린 뒤에 한다
        if let Some(code) = app.pending_run() {
            let output = run_code(code);
            app.finish_run(output);
            continue;
        }
        let key = match held.take() {
            Some(key) => key,
            None => {
                // 로고가 보이면 다음 프레임까지만 키를 기다린다
                if let Some(wait) = app.frame_wait()
                    && !event::poll(wait)?
                {
                    continue;
                }
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => key,
                    _ => continue,
                }
            }
        };
        // 이미 와 있는 이벤트만 (기다리지 않는다)
        held = app.on_burst(key, || {
            if event::poll(Duration::ZERO)? {
                event::read().map(Some)
            } else {
                Ok(None)
            }
        })?;
        recorder.record(app.progress());
    }
    Ok(())
}

fn main() -> ExitCode {
    let lessons = match load_lessons(Path::new(LESSONS_DIR)) {
        Ok(lessons) if !lessons.is_empty() => lessons,
        Ok(_) => {
            eprintln!("no lesson files in {LESSONS_DIR}");
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("failed to load lessons: {e}");
            return ExitCode::FAILURE;
        }
    };
    let start = match std::env::args().nth(1) {
        None => None,
        Some(arg) => match arg.parse::<usize>() {
            Ok(n) if (1..=lessons.len()).contains(&n) => Some(n - 1),
            _ => {
                eprintln!("usage: cargo run -- [lesson number 1-{}]", lessons.len());
                return ExitCode::FAILURE;
            }
        },
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("playrust must run in a terminal (tty).");
        return ExitCode::FAILURE;
    }

    // 지난 진행 기록이 있으면 다 푼 레슨을 표시하고, 레슨 번호를 주지 않았으면 마지막 레슨에서 시작
    let path = Progress::default_path();
    let (saved, load_error) = match path.as_deref().map(Progress::load) {
        Some(Ok(saved)) => (saved, None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    let mut app = App::new(lessons);
    app.start_logo();
    let resume = saved.as_ref().and_then(|progress| app.restore(progress));
    app.start(start.or(resume));
    let mut recorder = Recorder {
        path,
        saved,
        error: None,
    };
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app, &mut recorder);
    execute!(io::stdout(), SetCursorStyle::DefaultUserShape).ok();
    ratatui::restore();
    if let Some(e) = load_error {
        eprintln!("warning: ignored unreadable progress file: {e}");
    }
    if let Some(e) = recorder.error {
        eprintln!("warning: failed to save progress: {e}");
    }
    if let Err(e) = result {
        eprintln!("terminal error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
