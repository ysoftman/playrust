//! 아래 결과 창 오른쪽 무대에서 되풀이되는 PLAY RUST 로고 애니메이션.
//!
//! swarmy 의 시작 화면처럼 로고의 점 하나하나가 벌(파티클)이 되어 무대 밖에서 나선을 그리며
//! 날아와 로고를 이룬다. 다 모이면 빛 물결이 지나가고 몇 마리는 로고 둘레를 돌며, 잠시 뒤 다시
//! 흩어졌다가 처음부터 되풀이한다 (바퀴마다 날아오는 길은 다르다).
//! 점자(braille) 글자 한 칸이 2x4 점이라 글자 칸보다 촘촘한 점으로 그린다.
//! 무작위 값은 (벌 번호, 용도, 바퀴) 해시라 같은 시각이면 늘 같은 그림이다

use std::f32::consts::TAU;
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use super::style::{COMMENT, GRAY, ORANGE, RED, YELLOW};

/// 무대(아래 결과 창 오른쪽 칸) 폭. 로고(23칸) 양옆으로 벌이 돌 자리를 둔다
pub(super) const STAGE_WIDTH: u16 = 30;
/// 무대(와 옆 결과 창)의 최소 높이: 로고, 빈 줄, 문구와 위아래 여백 한 줄씩
pub(super) const STAGE_HEIGHT: u16 = LOGO_LINES as u16 + 4;
/// 무대를 둘 본문 최소 크기: 옆 결과 창이 80칸, 위 본문이 16줄 남는 크기
pub(super) const STAGE_MIN_BODY: (u16, u16) = (STAGE_WIDTH + 80, STAGE_HEIGHT + 16);
/// 애니메이션 프레임 간격 (약 30fps)
pub(super) const FRAME: Duration = Duration::from_millis(33);

/// 한 바퀴(초): 모여들기 → 머물기(빛 물결, 둘레 비행) → 흩어지기 → 빈 무대
const PERIOD: f64 = 9.0;
/// 흩어지기 시작 (벌마다 조금씩 늦게 떠난다)
const LEAVE: f32 = 6.2;
/// 다 모인 로고를 왼쪽에서 오른쪽으로 지나가는 빛 물결의 시작 시각과 길이
const WAVES: [f32; 2] = [1.9, 4.4];
const WAVE_LEN: f32 = 0.6;
/// 로고 둘레를 도는 벌이 보이는 동안과 마릿수
const ORBIT: (f32, f32) = (1.4, 6.6);
const ORBITERS: u64 = 14;
/// 로고 아래 문구와 타자 치듯 나오기 시작하는 시각
const TAGLINE: &str = "read · run · quiz";
const TYPE_AT: f32 = 2.1;

/// 5x5 픽셀 글꼴
const FONT: [(char, [&str; 5]); 8] = [
    ('P', ["████ ", "█   █", "████ ", "█    ", "█    "]),
    ('L', ["█    ", "█    ", "█    ", "█    ", "█████"]),
    ('A', [" ███ ", "█   █", "█████", "█   █", "█   █"]),
    ('Y', ["█   █", " █ █ ", "  █  ", "  █  ", "  █  "]),
    ('R', ["████ ", "█   █", "████ ", "█  █ ", "█   █"]),
    ('U', ["█   █", "█   █", "█   █", "█   █", " ███ "]),
    ('S', [" ████", "█    ", " ███ ", "    █", "████ "]),
    ('T', ["█████", "  █  ", "  █  ", "  █  ", "  █  "]),
];
/// 위아래로 쌓는 두 단어 (네 글자씩이라 폭이 같다)
const WORDS: [&str; 2] = ["PLAY", "RUST"];
/// 단어 사이 빈 픽셀 줄 수
const WORD_GAP: usize = 2;
/// 로고 크기(픽셀). 픽셀 하나는 점 2x2 라 열 수가 글자 칸 수, 행 수의 반이 글자 줄 수
const LOGO_COLS: usize = 4 * 6 - 1;
const LOGO_ROWS: usize = 5 * 2 + WORD_GAP;
const LOGO_LINES: usize = LOGO_ROWS / 2;

/// 칸 안 점 (dx, dy) 의 점자 비트
const DOT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// 로고 픽셀 (열, 행)
fn pixels() -> Vec<(usize, usize)> {
    let mut pixels = Vec::new();
    for (w, word) in WORDS.iter().enumerate() {
        for (i, ch) in word.chars().enumerate() {
            let Some((_, glyph)) = FONT.iter().find(|(c, _)| *c == ch) else {
                continue;
            };
            for (r, line) in glyph.iter().enumerate() {
                for (c, pix) in line.chars().enumerate() {
                    if pix == '█' {
                        pixels.push((i * 6 + c, w * (5 + WORD_GAP) + r));
                    }
                }
            }
        }
    }
    pixels
}

/// splitmix64 로 섞은 해시
fn hash(a: u64, b: u64, c: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ c.wrapping_mul(0x1656_67B1_9E37_79F9);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// 0 이상 1 미만
fn unit(a: u64, b: u64, c: u64) -> f32 {
    (hash(a, b, c) % 10_000) as f32 / 10_000.0
}

fn ease_out(u: f32) -> f32 {
    1.0 - (1.0 - u).powi(3)
}

fn lerp(a: Color, b: Color, k: f32) -> Color {
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
            let k = k.clamp(0.0, 1.0);
            let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * k) as u8;
            Color::Rgb(m(r1, r2), m(g1, g2), m(b1, b2))
        }
        _ => a,
    }
}

/// 로고 색: 왼쪽 위 노랑 → 주황 → 오른쪽 아래 빨강 (녹슨 쇠 색)
fn gradient(k: f32) -> Color {
    if k < 0.5 {
        lerp(YELLOW, ORANGE, k * 2.0)
    } else {
        lerp(ORANGE, RED, (k - 0.5) * 2.0)
    }
}

/// 로고와 그 아래 빈 줄·문구 줄을 합친 높이
const BLOCK_LINES: usize = LOGO_LINES + 2;

/// 폭 cw, 높이 ch 칸 무대에서 로고 왼쪽 위 칸. 로고와 문구를 묶어 가운데에 둔다
/// (무대가 결과 창 높이만큼 길어져도 위아래 여백이 같다)
fn origin(cw: usize, ch: usize) -> (usize, usize) {
    ((cw - LOGO_COLS) / 2, (ch - BLOCK_LINES) / 2)
}

/// area 안에 시작 후 time 초의 장면을 그린다. 로고와 그 아래 문구를 가운데에 두고
/// 벌은 area 밖으로 나가면 그리지 않는다. 로고가 들어가지 않는 크기면 아무것도 그리지 않는다
pub(super) fn draw(buf: &mut Buffer, area: Rect, time: f64) {
    let area = area.intersection(buf.area);
    let (cw, ch) = (usize::from(area.width), usize::from(area.height));
    if cw < LOGO_COLS + 2 || ch < BLOCK_LINES {
        return;
    }
    let cycle = (time.max(0.0) / PERIOD).floor();
    let t = (time.max(0.0) - cycle * PERIOD) as f32;
    let seed = cycle as u64;

    // 로고 자리(칸)와 점 좌표
    let (left, top) = origin(cw, ch);
    let (dw, dh) = (cw * 2, ch * 4);
    let (lx, ly) = (left * 2, top * 4);
    let (lw, lh) = ((LOGO_COLS * 2) as f32, (LOGO_ROWS * 2) as f32);
    let (cx, cy) = (lx as f32 + lw / 2.0, ly as f32 + lh / 2.0);
    // 벌이 출발·도착하는 먼 곳: 로고 가운데에서 무대 크기만큼 떨어진 타원 위 (대개 무대 밖)
    let (reach_x, reach_y) = (dw as f32 * 0.9, dh as f32 * 0.9);

    let mut bits = vec![0u8; cw * ch];
    let mut settled = vec![false; cw * ch];
    let mut plot = |x: f32, y: f32, home: bool| {
        if x < 0.0 || y < 0.0 || x >= dw as f32 || y >= dh as f32 {
            return;
        }
        let (xi, yi) = (x as usize, y as usize);
        let cell = (yi / 4) * cw + xi / 2;
        bits[cell] |= DOT[xi % 2][yi % 4];
        if home {
            settled[cell] = true;
        }
    };

    // 로고 점마다 벌 한 마리: 저마다 출발 방향, 늦음, 빠르기, 도는 방향이 다르다
    for (n, &(c, r)) in pixels().iter().enumerate() {
        let col = c as f32 / LOGO_COLS as f32;
        for d in 0..4 {
            let id = (n * 4 + d) as u64;
            let rnd = |k: u64| unit(id, k, seed);
            let (tx, ty) = ((lx + c * 2 + d % 2) as f32, (ly + r * 2 + d / 2) as f32);
            // 왼쪽 열일수록 먼저 오고 먼저 떠난다
            let arrive = 0.1 + rnd(1) * 0.6 + col * 0.3;
            let fly_in = 0.7 + rnd(2) * 0.35;
            let leave = LEAVE + rnd(3) * 0.5 + col * 0.3;
            let fly_out = 0.8 + rnd(4) * 0.3;
            // 날아가는 방향(먼 곳)과 남은 거리 비율 k (0 이면 제자리)
            let (bearing, k) = if t < arrive {
                continue;
            } else if t < arrive + fly_in {
                (rnd(5), 1.0 - ease_out((t - arrive) / fly_in))
            } else if t < leave {
                plot(tx, ty, true);
                continue;
            } else if t < leave + fly_out {
                let u = (t - leave) / fly_out;
                (rnd(6), u * u)
            } else {
                continue;
            };
            let a = bearing * TAU;
            let (ox, oy) = (cx + a.cos() * reach_x - tx, cy + a.sin() * reach_y - ty);
            // 거리가 줄며 돌아 나선이 되고, 나는 동안은 붕붕 떤다
            let dir = if hash(id, 7, seed).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let spin = dir * (1.6 + rnd(8) * 2.2);
            let (s, co) = (k * spin).sin_cos();
            let buzz = k * 3.0;
            let x = tx + (ox * co - oy * s) * k + (t * 23.0 + rnd(9) * 40.0).sin() * buzz;
            let y = ty + (ox * s + oy * co) * k + (t * 19.0 + rnd(10) * 40.0).cos() * buzz;
            plot(x, y, false);
        }
    }

    // 다 모인 동안 몇 마리는 로고 둘레를 돈다
    if (ORBIT.0..ORBIT.1).contains(&t) {
        // 낮은 무대에서도 위아래로 다 잘리지 않게 세로 반지름은 로고 높이만큼
        let (rx, ry) = (lw * 0.62, lh * 0.75);
        for i in 0..ORBITERS {
            let rnd = |k: u64| unit(i, k, seed ^ 0x0b17);
            let dir = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let a = t * (0.8 + rnd(1) * 1.4) * dir + rnd(2) * TAU;
            let scale = 0.85 + rnd(3) * 0.4;
            let x = cx + a.cos() * rx * scale + (t * 31.0 + i as f32).sin() * 1.5;
            let y = cy + a.sin() * ry * scale + (t * 27.0 + i as f32).cos() * 1.5;
            plot(x, y, false);
        }
    }

    // 칠하기: 자리 잡은 점은 로고 색(물결이 지나가면 밝게), 나는 점은 흐리게
    let wave = WAVES
        .iter()
        .map(|&w| (t - w) / WAVE_LEN)
        .find(|p| (0.0..=1.0).contains(p))
        .map(|p| p * 1.3 - 0.15);
    for yi in 0..ch {
        for xi in 0..cw {
            let b = bits[yi * cw + xi];
            if b == 0 {
                continue;
            }
            let kx = ((xi as f32 - left as f32) / LOGO_COLS as f32).clamp(0.0, 1.0);
            let ky = ((yi as f32 - top as f32) / LOGO_LINES as f32).clamp(0.0, 1.0);
            let base = gradient(kx * 0.6 + ky * 0.4);
            let color = if settled[yi * cw + xi] {
                match wave.map(|w| (kx - w).abs()) {
                    Some(d) if d < 0.1 => lerp(base, Color::Rgb(0xff, 0xff, 0xff), (0.1 - d) * 8.5),
                    _ => base,
                }
            } else {
                lerp(base, GRAY, 0.5)
            };
            let (x, y) = (area.x + xi as u16, area.y + yi as u16);
            buf[(x, y)]
                .set_char(char::from_u32(0x2800 + u32::from(b)).unwrap_or(' '))
                .set_fg(color);
        }
    }

    // 문구: 다 모이면 타자 치듯 나오고, 흩어질 때 지워진다
    let len = TAGLINE.chars().count();
    let shown = if t < TYPE_AT {
        0
    } else if t < LEAVE {
        ((t - TYPE_AT) * 24.0) as usize
    } else {
        len.saturating_sub(((t - LEAVE) * 30.0) as usize)
    }
    .min(len);
    if shown > 0 && len <= cw {
        let text: String = TAGLINE.chars().take(shown).collect();
        let x = area.x + ((cw - len) / 2) as u16;
        let y = area.y + (top + LOGO_LINES + 1) as u16;
        buf.set_string(x, y, text, Style::new().fg(COMMENT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 로고가 다 모여 있고 빛 물결이 없는 시각
    const SETTLED: f64 = 3.5;

    fn render(area: Rect, full: Rect, time: f64) -> Buffer {
        let mut buf = Buffer::empty(full);
        draw(&mut buf, area, time);
        buf
    }

    fn braille(buf: &Buffer, x: u16, y: u16) -> u8 {
        let c = buf[(x, y)].symbol().chars().next().unwrap_or(' ');
        u32::from(c)
            .checked_sub(0x2800)
            .and_then(|b| u8::try_from(b).ok())
            .unwrap_or(0)
    }

    #[test]
    fn logo_is_two_words_of_equal_width() {
        let pixels = pixels();
        assert!(pixels.iter().all(|&(c, r)| c < LOGO_COLS && r < LOGO_ROWS));
        // 두 단어 모두 첫 열과 끝 열을 쓴다
        for (w, word) in WORDS.iter().enumerate() {
            let rows = w * (5 + WORD_GAP)..w * (5 + WORD_GAP) + 5;
            let cols: Vec<usize> = pixels
                .iter()
                .filter(|(_, r)| rows.contains(r))
                .map(|&(c, _)| c)
                .collect();
            assert_eq!(cols.iter().min(), Some(&0), "{word}");
            assert_eq!(cols.iter().max(), Some(&(LOGO_COLS - 1)), "{word}");
        }
    }

    #[test]
    fn settled_logo_draws_every_pixel_in_the_middle() {
        for h in [STAGE_HEIGHT, 20] {
            settled_logo(h);
        }
    }

    /// 높이 h 무대에 다 모인 로고와 문구가 가운데에 있다
    fn settled_logo(h: u16) {
        let area = Rect::new(0, 0, STAGE_WIDTH, h);
        let buf = render(area, area, SETTLED);
        let (left, top) = origin(30, usize::from(h));
        assert_eq!(top, (usize::from(h) - LOGO_LINES - 2) / 2);
        // 픽셀마다 점 2x2 가 그 칸에 있다 (둘레를 도는 벌이 점을 더할 수는 있다)
        let mut want = vec![0u8; 30 * area.height as usize];
        for (c, r) in pixels() {
            for d in 0..4 {
                let (dx, dy) = (d % 2, r * 2 + d / 2);
                want[(top + dy / 4) * 30 + left + c] |= DOT[dx][dy % 4];
            }
        }
        for y in 0..area.height {
            for x in 0..30u16 {
                let w = want[usize::from(y) * 30 + usize::from(x)];
                assert_eq!(braille(&buf, x, y) & w, w, "h {} ({x}, {y})", area.height);
            }
        }
        // 문구는 로고 아래 빈 줄 다음 줄 가운데 (둘레를 도는 벌이 양옆에 있을 수 있다)
        let y = to_u16(top + LOGO_LINES + 1);
        let line: String = (0..30u16).map(|x| buf[(x, y)].symbol()).collect();
        let x = line.find(TAGLINE).expect("문구");
        assert_eq!(
            line[..x].chars().count(),
            (30 - TAGLINE.chars().count()) / 2
        );
    }

    #[test]
    fn stage_is_empty_between_loops() {
        let area = Rect::new(0, 0, STAGE_WIDTH, 20);
        for time in [0.0, 0.05, 8.8, PERIOD + 0.05, 3.0 * PERIOD - 0.1] {
            let buf = render(area, area, time);
            assert!(
                buf.content().iter().all(|cell| cell.symbol() == " "),
                "{time}"
            );
        }
    }

    #[test]
    fn loops_with_different_flights_and_same_logo() {
        let area = Rect::new(0, 0, STAGE_WIDTH, 20);
        // 바퀴마다 날아오는 길은 다르고
        assert_ne!(render(area, area, 0.8), render(area, area, PERIOD + 0.8));
        // 다 모인 로고 칸은 같다 (둘레를 도는 벌은 달라도 된다)
        let a = render(area, area, SETTLED);
        let b = render(area, area, PERIOD * 5.0 + SETTLED);
        let (left, top) = origin(30, 20);
        for (c, r) in pixels() {
            let (x, y) = (to_u16(left + c), to_u16(top + r / 2));
            assert_eq!(braille(&a, x, y) != 0, braille(&b, x, y) != 0);
        }
    }

    fn to_u16(n: usize) -> u16 {
        u16::try_from(n).unwrap()
    }

    #[test]
    fn never_draws_outside_its_area() {
        let full = Rect::new(0, 0, 60, 30);
        let area = Rect::new(20, 4, STAGE_WIDTH, 20);
        for i in 0..400 {
            let time = f64::from(i) * 0.05;
            let buf = render(area, full, time);
            for y in 0..30 {
                for x in 0..60 {
                    if !area.contains((x, y).into()) {
                        assert_eq!(buf[(x, y)].symbol(), " ", "{time}s ({x}, {y})");
                    }
                }
            }
        }
    }

    #[test]
    fn too_small_area_draws_nothing() {
        for (w, h) in [(0, 0), (1, 1), (24, 20), (30, 7)] {
            let full = Rect::new(0, 0, 40, 30);
            let buf = render(Rect::new(2, 2, w, h), full, SETTLED);
            assert!(
                buf.content().iter().all(|cell| cell.symbol() == " "),
                "{w}x{h}"
            );
        }
        // area 가 버퍼 밖으로 나가도 버퍼 안쪽만 그린다
        let full = Rect::new(0, 0, 40, 30);
        let buf = render(Rect::new(5, 10, STAGE_WIDTH, 40), full, SETTLED);
        assert!(buf.content().iter().any(|cell| cell.symbol() != " "));
    }
}
