# playrust

Rust 개념을 읽고 예제 실행과 빈칸 퀴즈로 배우는 터미널 TUI 학습 앱입니다.

```sh
cargo build        # 빌드
cargo run          # 실행 (기록이 있으면 마지막 레슨, 없으면 목차 팝업)
cargo run -- 3     # 3번 레슨에서 시작
```

진행 기록(마지막으로 본 레슨, 다 푼 레슨)은 `$XDG_STATE_HOME/playrust/progress.toml`
(기본 `~/.local/state/playrust/progress.toml`)에 저장됩니다. 지우면 처음부터 시작합니다.
