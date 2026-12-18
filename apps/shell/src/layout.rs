//! A small flex layout: items laid out one after another along an axis,
//! horizontal or vertical, so a strip of items (the bar) is described once
//! and drawn the same way on any edge.

use norbanner_core::geom::Rect;

/// The direction items run in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Vertical,
    Horizontal,
}

impl Axis {
    /// The long axis of a rectangle.
    pub fn of(r: Rect) -> Self {
        if r.w > r.h {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    }

    /// Where the rectangle starts and how long it is along this axis.
    pub fn span(self, r: Rect) -> (f32, f32) {
        match self {
            Axis::Vertical => (r.y, r.h),
            Axis::Horizontal => (r.x, r.w),
        }
    }

    /// Where the rectangle starts and how long it is across this axis.
    pub fn cross(self, r: Rect) -> (f32, f32) {
        match self {
            Axis::Vertical => (r.x, r.w),
            Axis::Horizontal => (r.y, r.h),
        }
    }

    /// The rectangle spanning `main` along this axis and `cross` across it.
    pub fn rect(self, (start, len): (f32, f32), (cross, thick): (f32, f32)) -> Rect {
        match self {
            Axis::Vertical => Rect::new(cross, start, thick, len),
            Axis::Horizontal => Rect::new(start, cross, len, thick),
        }
    }
}

/// Where the items go when they leave room over (and no item grows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Justify {
    Start,
    Center,
    /// The first item at the start, the last at the end and the room
    /// shared equally between them (CSS's `space-between`); a single item
    /// stays at the start.
    SpaceBetween,
}

/// One item: the length it wants and its share of any room left over.
/// An item that wants nothing and grows by nothing is hidden: it takes no
/// room and no gap.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item {
    pub basis: f32,
    pub grow: f32,
}

impl Item {
    pub fn fixed(basis: f32) -> Self {
        Item { basis, grow: 0.0 }
    }

    pub fn grow(grow: f32) -> Self {
        Item { basis: 0.0, grow }
    }

    pub fn shown(&self) -> bool {
        self.basis > 0.0 || self.grow > 0.0
    }
}

/// The length the shown items need, gaps between them included.
pub fn needed(items: &[Item], gap: f32) -> f32 {
    let shown = items.iter().filter(|i| i.shown()).count();
    items
        .iter()
        .filter(|i| i.shown())
        .map(|i| i.basis)
        .sum::<f32>()
        + gap * shown.saturating_sub(1) as f32
}

/// Lays the items out from `start` over `span`: each gets its basis, the
/// growing ones share what is left, and without growing items `justify`
/// says where the group sits. Returns each item's start and length, or
/// `None` for hidden items.
pub fn flex(
    items: &[Item],
    start: f32,
    span: f32,
    gap: f32,
    justify: Justify,
) -> Vec<Option<(f32, f32)>> {
    let left = (span - needed(items, gap)).max(0.0);
    let grow: f32 = items.iter().filter(|i| i.shown()).map(|i| i.grow).sum();
    let shown = items.iter().filter(|i| i.shown()).count();
    let mut pos = start;
    // The room over goes before the group (centred) or between the items.
    let mut between = 0.0;
    if grow <= 0.0 {
        match justify {
            Justify::Start => {}
            Justify::Center => pos += left / 2.0,
            Justify::SpaceBetween if shown > 1 => between = left / (shown - 1) as f32,
            Justify::SpaceBetween => {}
        }
    }
    items
        .iter()
        .map(|item| {
            if !item.shown() {
                return None;
            }
            let extra = if grow > 0.0 {
                left * item.grow / grow
            } else {
                0.0
            };
            let len = item.basis + extra;
            let at = pos;
            pos += len + gap + between;
            Some((at, len))
        })
        .collect()
}

/// Keeps what lies between exactly two growing items (the bar's two
/// spacers) in the middle of `start..start + span`, as CSS grid's
/// `1fr auto 1fr` does: whatever the lengths of the items before and after
/// it, the middle group stays centred, moving only as far as it must not
/// to run into them. The two growing items give and take the room. Nothing
/// changes with any other number of growing items, or nothing between them.
pub fn centre_middle(
    slots: &mut [Option<(f32, f32)>],
    items: &[Item],
    start: f32,
    span: f32,
    gap: f32,
) {
    let mut growers = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.shown() && item.grow > 0.0)
        .map(|(n, _)| n);
    let (Some(a), Some(b), None) = (growers.next(), growers.next(), growers.next()) else {
        return;
    };
    let (Some((a_at, a_len)), Some((b_at, b_len))) = (slots[a], slots[b]) else {
        return;
    };
    let middle: Vec<usize> = (a + 1..b).filter(|&n| slots[n].is_some()).collect();
    let (Some(&first), Some(&last)) = (middle.first(), middle.last()) else {
        return;
    };
    let (Some((from, _)), Some((last_at, last_len))) = (slots[first], slots[last]) else {
        return;
    };
    let length = last_at + last_len - from;
    // As far as the growing items can shrink: to nothing, gaps kept.
    let lowest = a_at + gap;
    let highest = b_at + b_len - gap - length;
    if lowest > highest {
        return;
    }
    let shift = (start + (span - length) / 2.0).clamp(lowest, highest) - from;
    for &n in &middle {
        if let Some((at, _)) = &mut slots[n] {
            *at += shift;
        }
    }
    slots[a] = Some((a_at, a_len + shift));
    slots[b] = Some((b_at + shift, b_len - shift));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_items_share_the_room_left() {
        let items = [
            Item::fixed(10.0),
            Item::grow(1.0),
            Item::fixed(20.0),
            Item::grow(1.0),
        ];
        let out = flex(&items, 0.0, 100.0, 5.0, Justify::Start);
        // 30 fixed + 15 of gaps leaves 55, half each.
        assert_eq!(out[0], Some((0.0, 10.0)));
        assert_eq!(out[1], Some((15.0, 27.5)));
        assert_eq!(out[2], Some((47.5, 20.0)));
        assert_eq!(out[3], Some((72.5, 27.5)));
    }

    #[test]
    fn hidden_items_take_no_room_nor_gap() {
        let items = [Item::fixed(10.0), Item::fixed(0.0), Item::fixed(10.0)];
        let out = flex(&items, 0.0, 100.0, 4.0, Justify::Start);
        assert_eq!(out, vec![Some((0.0, 10.0)), None, Some((14.0, 10.0))]);
        assert_eq!(needed(&items, 4.0), 24.0);
    }

    #[test]
    fn centred_items_sit_in_the_middle() {
        let items = [Item::fixed(10.0), Item::fixed(10.0)];
        let out = flex(&items, 100.0, 100.0, 0.0, Justify::Center);
        assert_eq!(out, vec![Some((140.0, 10.0)), Some((150.0, 10.0))]);
    }

    #[test]
    fn crowded_items_keep_their_length() {
        let items = [Item::fixed(60.0), Item::grow(1.0), Item::fixed(60.0)];
        let out = flex(&items, 0.0, 100.0, 0.0, Justify::Center);
        assert_eq!(
            out,
            vec![Some((0.0, 60.0)), Some((60.0, 0.0)), Some((60.0, 60.0))]
        );
    }

    #[test]
    fn space_between_puts_the_ends_on_the_edges() {
        let items = [Item::fixed(10.0), Item::fixed(10.0), Item::fixed(10.0)];
        // 30 of items and 10 of gaps leave 60, 30 in each space.
        let out = flex(&items, 100.0, 100.0, 5.0, Justify::SpaceBetween);
        assert_eq!(
            out,
            vec![
                Some((100.0, 10.0)),
                Some((145.0, 10.0)),
                Some((190.0, 10.0))
            ]
        );
        // Hidden items take no space of their own.
        let items = [Item::fixed(10.0), Item::fixed(0.0), Item::fixed(10.0)];
        let out = flex(&items, 0.0, 100.0, 0.0, Justify::SpaceBetween);
        assert_eq!(out, vec![Some((0.0, 10.0)), None, Some((90.0, 10.0))]);
        // A single item stays at the start, and exactly fitting items keep
        // their gaps.
        let out = flex(&[Item::fixed(10.0)], 0.0, 100.0, 0.0, Justify::SpaceBetween);
        assert_eq!(out, vec![Some((0.0, 10.0))]);
        let items = [Item::fixed(10.0), Item::fixed(10.0)];
        let out = flex(&items, 0.0, 28.0, 8.0, Justify::SpaceBetween);
        assert_eq!(out, vec![Some((0.0, 10.0)), Some((18.0, 10.0))]);
    }

    /// The bar's usual shape: a group, a spacer, the middle group, a spacer
    /// and a longer group.
    fn three_groups(left: f32, middle: f32, right: f32) -> [Item; 5] {
        [
            Item::fixed(left),
            Item::grow(1.0),
            Item::fixed(middle),
            Item::grow(1.0),
            Item::fixed(right),
        ]
    }

    #[test]
    fn the_middle_group_stays_in_the_middle() {
        let items = three_groups(100.0, 200.0, 300.0);
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        // Equal spacers alone centre it in the gap the sides leave.
        assert_eq!(out[2], Some((300.0, 200.0)));
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        // Centred on the whole bar, the spacers sharing the room unevenly.
        assert_eq!(out[2], Some((400.0, 200.0)));
        assert_eq!(out[1], Some((110.0, 280.0)));
        assert_eq!(out[3], Some((610.0, 80.0)));
        // Both ends stay put.
        assert_eq!(out[0], Some((0.0, 100.0)));
        assert_eq!(out[4], Some((700.0, 300.0)));
        // It does not move when the sides change length.
        let items = three_groups(300.0, 200.0, 100.0);
        let mut out = flex(&items, 50.0, 1000.0, 10.0, Justify::Start);
        centre_middle(&mut out, &items, 50.0, 1000.0, 10.0);
        assert_eq!(out[2], Some((450.0, 200.0)));
    }

    #[test]
    fn the_middle_group_gives_way_to_a_long_side() {
        // The right group reaches past the middle: the middle group stops
        // a gap before it, without overlapping.
        let items = three_groups(50.0, 200.0, 600.0);
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        assert_eq!(out[2], Some((180.0, 200.0)));
        assert_eq!(out[3], Some((390.0, 0.0)));
        assert_eq!(out[4], Some((400.0, 600.0)));
        // No room at all: nothing moves.
        let items = three_groups(400.0, 200.0, 400.0);
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        let before = out.clone();
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        assert_eq!(out, before);
    }

    #[test]
    fn only_a_middle_between_two_growing_items_is_centred() {
        // One spacer: the items keep their places.
        let items = [Item::fixed(100.0), Item::grow(1.0), Item::fixed(200.0)];
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        let before = out.clone();
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        assert_eq!(out, before);
        // Three spacers: no single middle.
        let items = [
            Item::grow(1.0),
            Item::fixed(100.0),
            Item::grow(1.0),
            Item::fixed(100.0),
            Item::grow(1.0),
        ];
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        let before = out.clone();
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        assert_eq!(out, before);
        // Nothing shown between the spacers.
        let items = [
            Item::fixed(100.0),
            Item::grow(1.0),
            Item::fixed(0.0),
            Item::grow(1.0),
            Item::fixed(300.0),
        ];
        let mut out = flex(&items, 0.0, 1000.0, 10.0, Justify::Start);
        let before = out.clone();
        centre_middle(&mut out, &items, 0.0, 1000.0, 10.0);
        assert_eq!(out, before);
    }

    #[test]
    fn rects_follow_the_axis() {
        let r = Axis::Vertical.rect((10.0, 30.0), (2.0, 8.0));
        assert_eq!((r.x, r.y, r.w, r.h), (2.0, 10.0, 8.0, 30.0));
        let r = Axis::Horizontal.rect((10.0, 30.0), (2.0, 8.0));
        assert_eq!((r.x, r.y, r.w, r.h), (10.0, 2.0, 30.0, 8.0));
        assert_eq!(Axis::of(Rect::new(0.0, 0.0, 100.0, 20.0)), Axis::Horizontal);
    }
}
