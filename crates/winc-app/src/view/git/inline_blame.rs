//! 当前行追溯的悬停详情卡：完整提交说明、作者与时间；短提交号与说明可点跳到日志。

use std::borrow::Cow;

use super::super::ui_text_small;
use super::super::*;
use crate::app::git::log::{local_text, short};
use crate::theme::RADIUS_POPUP;
use crate::view::popover::{EDGE, edge_above, edge_below};
use winc_i18n::t;

/// 详情卡片的宽度上限（逻辑像素），与提交历史详情卡相近。
const CARD_W: f32 = 380.0;
/// 详情卡片的内边距（逻辑像素）。
const CARD_PAD: f32 = 10.0;
/// 详情卡片中一行文字的高度（逻辑像素）。
const CARD_LINE: f32 = 18.0;
/// 详情卡片中首行与说明之间的留白（逻辑像素）。
const CARD_GAP: f32 = 6.0;
/// 说明最多显示的行数；更长时截断，完整说明在日志中查看。
const CARD_MESSAGE_LINES: usize = 12;

/// 绘制悬停在行尾当前行追溯第 `line` 行时的详情卡，并把卡片与可点区域写入 [`App::hits`]。
///
/// 卡片贴着行尾标注的上沿或下沿（细边框外沿紧挨标注，指针移入卡片时不经过空白），短提交号
/// 与提交说明可点跳到日志。命中区包含卡片与标注之间的空隙，以便指针从标注移到卡片上时保持
/// 悬停。
pub(in crate::view) fn draw_inline_blame_card(
    app: &mut App,
    frame: &mut Frame<'_>,
    line: usize,
    opacity: f32,
) {
    let Some((anchor, hit_line)) = app.hits.inline_blame else {
        return;
    };
    if hit_line != line {
        return;
    }
    let Some(commit) = app.blame_commit(line).filter(|c| !c.uncommitted) else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let message = app.inline_blame_message(&commit);
    let abs = local_text(commit.time, commit.offset);
    let rel = crate::app::git::blame::blame_time(&commit, now);
    let time = t!(
        "git-history-card-time",
        relative = rel.as_str(),
        absolute = abs.as_str()
    );
    let byline = t!("git-history-card-byline", time = time);
    let p = &*app.palette;
    let size = app.fonts.ui_small;
    let window = app.layout.window;
    let room = CARD_W.min(window.w - 8.0) - 2.0 * CARD_PAD;
    let lines = card_lines(frame, size, &message, room);
    let short_oid = short(&commit.oid);
    let mut measure = |text: &str| frame.measure(Font::ui(size), text);
    let short_w = measure(short_oid);
    let header = measure(&commit.author) + measure(&byline) + 2.0 * CARD_GAP + short_w;
    let mut content = header;
    for text in &lines {
        content = content.max(measure(text));
    }
    let width = content.min(room) + 2.0 * CARD_PAD;
    let line_h = |text: &str| {
        if text.is_empty() {
            CARD_LINE / 2.0
        } else {
            CARD_LINE
        }
    };
    let message_h: f32 = lines.iter().map(|text| line_h(text)).sum();
    let height = 2.0 * CARD_PAD + CARD_LINE + message_h + 2.0 * CARD_GAP;
    // 细边框外沿贴着标注：与诊断卡片相同，指针从标注移到卡片不经过卡片以外。
    let down = edge_below(anchor.bottom());
    let up = edge_above(anchor.y) - height;
    let fits_up = up >= window.y + 4.0;
    let fits_down = down + height <= window.bottom() - 4.0;
    let y = match (fits_up, fits_down) {
        (_, true) => down,
        (true, false) => up,
        _ if anchor.y - window.y > window.bottom() - anchor.bottom() => up,
        _ => down,
    };
    let right = (window.right() - width - 4.0).max(4.0);
    let x = (anchor.x + (anchor.w - width) / 2.0).clamp(4.0, right);
    let rect = Rect::new(x, y, width, height);
    let open_oid = Rect::new(
        rect.right() - CARD_PAD - short_w,
        rect.y + CARD_PAD,
        short_w,
        CARD_LINE,
    );
    let message_top = rect.y + CARD_PAD + CARD_LINE + CARD_GAP;
    let open_message = Rect::new(
        rect.x + CARD_PAD,
        message_top,
        (width - 2.0 * CARD_PAD).max(0.0),
        message_h.max(0.0),
    );
    let (mx, my) = app.mouse();
    let oid_hovered = open_oid.contains(mx, my);
    let message_hovered = open_message.contains(mx, my);
    frame.with_opacity(opacity, |frame| {
        crate::view::draw_card(frame, p, rect, RADIUS_POPUP, p.popup_bg);
        let left = rect.x + CARD_PAD;
        let mut y = rect.y + CARD_PAD;
        let row = |y: f32, h: f32| Rect::new(rect.x, y, rect.w, h);
        let after_author = ui_text_small(
            frame,
            app,
            left,
            row(y, CARD_LINE),
            &commit.author,
            p.text,
            rect,
        );
        ui_text_small(
            frame,
            app,
            after_author,
            row(y, CARD_LINE),
            &byline,
            p.text_muted,
            rect,
        );
        let oid_color = if oid_hovered { p.accent } else { p.text_muted };
        ui_text_small(
            frame,
            app,
            open_oid.x,
            row(y, CARD_LINE),
            short_oid,
            oid_color,
            rect,
        );
        y += CARD_LINE + CARD_GAP;
        // 首段用正文色（悬停可点时用强调色），空行之后的段落用次要色。
        let mut after_blank = false;
        for text in &lines {
            if text.is_empty() {
                after_blank = true;
            }
            let color = if message_hovered && !after_blank {
                p.accent
            } else if after_blank {
                p.text_muted
            } else {
                p.text
            };
            let h = line_h(text);
            ui_text_small(frame, app, left, row(y, h), text, color, rect);
            y += h;
        }
    });
    // 命中区含卡片与标注之间的空隙（及细边框外一圈），不含标注本身：标注仍走行尾命中。
    app.hits.inline_blame_card = Some((sticky_zone(anchor, rect), line));
    app.hits.inline_blame_open.clear();
    if open_message.h > 0.0 {
        app.hits.inline_blame_open.push((open_message, line));
    }
    app.hits.inline_blame_open.push((open_oid, line));
}

/// 返回从行尾标注移到详情卡时保持悬停的命中区：卡片本身，以及它与标注之间的空隙。
fn sticky_zone(anchor: Rect, card: Rect) -> Rect {
    let left = anchor.x.min(card.x);
    let right = anchor.right().max(card.right());
    let (top, bottom) = if card.y >= anchor.bottom() {
        (anchor.bottom(), card.bottom() + EDGE)
    } else if card.bottom() <= anchor.y {
        (card.y - EDGE, anchor.y)
    } else {
        (card.y - EDGE, card.bottom() + EDGE)
    };
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

/// 把说明 `message` 按宽度 `room` 折行；超过 [`CARD_MESSAGE_LINES`] 行时截断。
fn card_lines<'a>(
    frame: &mut Frame<'_>,
    size: f32,
    message: &'a str,
    room: f32,
) -> Vec<Cow<'a, str>> {
    let mut lines: Vec<Cow<'a, str>> = Vec::new();
    for paragraph in message.lines() {
        let measure = |text: &str| frame.measure(Font::ui(size), text);
        let wrapped = crate::layout::wrap_text(paragraph, room, measure);
        match wrapped.is_empty() {
            true => lines.push(Cow::Borrowed("")),
            false => lines.extend(wrapped.into_iter().map(Cow::Borrowed)),
        }
    }
    if lines.len() > CARD_MESSAGE_LINES {
        lines.truncate(CARD_MESSAGE_LINES);
        let last = lines.pop().unwrap_or_default();
        lines.push(Cow::Owned(format!("{last}…")));
    }
    lines
}
