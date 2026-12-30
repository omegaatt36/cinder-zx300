//! v0.5's USB-DAC readout ("Reference DAC", 2026-12-30): what the computer sends, large, and under it
//! what low latency counts. Drawn by [`crate::set5`] as [`crate::set5::Kind::Readout`], in the
//! theme's colours; the page's own rows hold the output, the switch and Start or Stop.
//!
//! It shows only what is measured. Without low latency nothing counts the buffer or the losses, so
//! there are no cells, not cells of 0.

use crate::canvas::{Canvas, W};
use crate::np5::Size;
use crate::text::{self, Family, FontSet, Weight};
use crate::theme::Theme;
use crate::widgets::{center, disc, fill_rect, right, shrink, sty};

/// One of low latency's figures ([`crate::usbdac::LlStats`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub name: String,
    pub value: String,
    /// Something was lost. Drawn reversed, not in a colour of its own: a theme's accent may be
    /// green, and it means "live" everywhere else.
    pub bad: bool,
}

/// What the readout shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    /// Sound is coming in: the dot is lit.
    pub live: bool,
    pub state: String,
    /// The running time; empty before the first sound.
    pub time: String,
    /// Over the large line: PCM or DSD, or nothing.
    pub kind: String,
    /// The large line: the rate, or that there is none yet.
    pub main: String,
    pub under: String,
    /// Two to a line; none while nothing counts.
    pub cells: Vec<Cell>,
}

const SIDE: i32 = 24;

/// The readout's height: at least and at most. The page's spare room goes to it.
pub fn height(size: Size, v: &Readout) -> (i32, i32) {
    let least = match (size, v.cells.is_empty()) {
        (_, true) => 240,
        (Size::Big, false) => 340,
        (Size::Huge, false) => 344,
    };
    (least, 640)
}

/// Draw the readout at `y` on screen, `h` tall.
pub fn draw(c: &mut Canvas, t: &Theme, f: &FontSet, size: Size, (y, h): (i32, i32), v: &Readout) {
    let big = size == Size::Big;
    let (sp, main, cap, val, cell) = match big {
        true => (22.0, 60.0, 19.0, 32.0, 86),
        false => (26.0, 64.0, 22.0, 36.0, 92),
    };
    let (left, edge) = (SIDE, W as i32 - SIDE);
    let mid = (W / 2) as f32;

    // The state, and how long.
    let base = y + if big { 32 } else { 36 };
    let d = if big { 14 } else { 16 };
    let dot = base - (sp * 0.35) as i32;
    let col = if v.live { t.acc } else { t.faint };
    disc(c, left + d / 2, dot, d as u32, col);
    let st = sty(
        Family::Sans,
        Weight::SemiBold,
        sp,
        if v.live { t.ink } else { t.dim },
        0.0,
    );
    text::draw(c, f, (left + d + 10) as f32, base as f32, &v.state, &st);
    let mono = sty(Family::Mono, Weight::Regular, sp - 1.0, t.dim, 0.0);
    right(c, f, edge as f32, base as f32, &v.time, &mono);

    // The format, in the middle of what is left over the counts.
    let grid = v.cells.len().div_ceil(2) as i32 * cell + if v.cells.is_empty() { 0 } else { 8 };
    let (top, foot) = (base + 8, y + h - grid);
    let words = sty(Family::Sans, crate::look::title_weight(), main, t.ink, 0.0);
    let words = shrink(f, &v.main, &words, (edge - left) as f32);
    let kind = sty(Family::Mono, Weight::Regular, cap, t.dim, 0.14);
    let under = sty(Family::Sans, Weight::Regular, sp + 2.0, t.dim, 0.0);
    let under = shrink(f, &v.under, &under, (edge - left) as f32);
    let rest = words.size + under.size * 1.5;
    // No room for a line of its own: beside the bits.
    let tight = rest + cap * 1.3 + 20.0 > (foot - top) as f32;
    let joined = format!("{}, {}", v.kind, v.under);
    let (kh, low) = match v.kind.is_empty() {
        true => (0.0, &v.under),
        false if tight => (0.0, &joined),
        false => (cap * 1.3, &v.under),
    };
    let block = kh + rest;
    let mut b = top as f32 + ((foot - top) as f32 - block) / 2.0;
    if kh > 0.0 {
        center(c, f, mid, (b + cap * 0.8).round(), &v.kind, &kind);
        b += kh;
    }
    let mb = (b + words.size * 0.84).round();
    center(c, f, mid, mb, &v.main, &words);
    b += words.size;
    center(c, f, mid, (b + under.size * 1.1).round(), low, &under);

    // The counts, two by two under a rule.
    crate::parts5::row_rule(c, t, 0, y + h - 1, W as i32);
    if v.cells.is_empty() {
        return;
    }
    fill_rect(c, left, foot, edge - left, 1, t.line);
    let name = sty(Family::Sans, Weight::Regular, cap, t.dim, 0.0);
    let col_w = (edge - left) / 2;
    for (k, it) in v.cells.iter().enumerate() {
        let (cx, cy) = (
            left + (k as i32 % 2) * col_w,
            foot + 6 + (k as i32 / 2) * cell,
        );
        text::draw(
            c,
            f,
            cx as f32,
            (cy + if big { 27 } else { 29 }) as f32,
            &it.name,
            &name,
        );
        let vb = (cy + if big { 66 } else { 72 }) as f32;
        let mut st = sty(Family::Sans, Weight::Bold, val, t.ink, 0.0);
        if it.bad {
            let w = text::measure(f, &it.value, &st) as i32 + 20;
            let bh = val as i32 + 4;
            fill_rect(c, cx, vb as i32 - (val * 0.86) as i32 - 3, w, bh, t.ink);
            st.color = t.bg;
            text::draw(c, f, (cx + 10) as f32, vb, &it.value, &st);
        } else {
            text::draw(c, f, cx as f32, vb, &it.value, &st);
        }
    }
}
