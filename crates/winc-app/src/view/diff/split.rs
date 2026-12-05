//! 并排差异连接带的命中区（拖动改左右宽度）；不绘制悬停/拖动高亮。

use super::*;

/// 返回连接带在正文中的命中区，排在其他差异部件之后。
pub(super) fn hit(parts: &DiffParts) -> Option<(Rect, DiffTarget)> {
    let area = parts.ribbon.intersect(parts.body);
    (area.w > 0.0 && area.h > 0.0).then_some((area, DiffTarget::Split))
}
