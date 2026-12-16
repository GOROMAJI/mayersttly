//! Ordering shared by native CEF Views and the headless restore tests.

pub(super) fn selected_id(ids: impl Iterator<Item = u64>, selected: usize) -> Option<u64> {
    ids.take(selected.saturating_add(1)).last()
}

pub(super) fn pinned_first<T>(tabs: &mut [T], pinned: impl Fn(&T) -> bool) {
    tabs.sort_by_key(|t| !pinned(t));
}

// Move pairs left to right after the two navigation arrows. Each move fixes
// one more slot. Other children (private badge, plus) keep their relative order.
pub(super) fn place<T>(pairs: &[(T, T)], mut move_to: impl FnMut(&T, i32)) {
    for (i, (button, close)) in pairs.iter().enumerate() {
        move_to(button, (2 + 2 * i) as i32);
        move_to(close, (3 + 2 * i) as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(bar: &mut Vec<i32>, tabs: &mut [(u64, bool)]) -> usize {
        pinned_first(tabs, |t| t.1);
        let pairs = tabs
            .iter()
            .map(|&(id, _)| (id as i32, -(id as i32)))
            .collect::<Vec<_>>();
        let mut moves = 0;
        place(&pairs, |item, index| {
            let from = bar.iter().position(|v| v == item).unwrap();
            let child = bar.remove(from);
            bar.insert(index as usize, child);
            moves += 1;
        });
        if !bar.contains(&103) {
            bar.push(103);
        }
        moves
    }

    #[test]
    fn restore_budget_and_interactive_append() {
        for n in 0..=32 {
            for private in [false, true] {
                for pattern in 0..4 {
                    let mut bar = vec![100, 101];
                    if private {
                        bar.push(102);
                    }
                    let mut tabs = vec![];
                    for id in 1..=n {
                        bar.extend([id, -id]);
                        tabs.push((
                            id as u64,
                            match pattern {
                                0 => false,
                                1 => true,
                                2 => id % 2 == 0,
                                _ => id % 3 == 1,
                            },
                        ));
                    }
                    assert_eq!(normalize(&mut bar, &mut tabs), 2 * n as usize);
                    for append in [false, true] {
                        if append && n < 32 {
                            bar.extend([33, -33]);
                            tabs.push((33, true));
                            normalize(&mut bar, &mut tabs);
                        }
                        let mut expected = vec![100, 101];
                        for &(id, _) in &tabs {
                            expected.extend([id as i32, -(id as i32)]);
                        }
                        if private {
                            expected.push(102);
                        }
                        expected.push(103);
                        assert_eq!(bar, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn selection_survives_stable_partition() {
        let mut tabs = [(1, false), (2, true), (3, false), (4, true)];
        let active = selected_id(tabs.iter().map(|t| t.0), 2);
        pinned_first(&mut tabs, |t| t.1);
        assert_eq!(active, Some(3));
        assert_eq!(tabs, [(2, true), (4, true), (1, false), (3, false)]);
        assert_eq!(selected_id([1, 2].into_iter(), usize::MAX), Some(2));
        assert_eq!(selected_id(std::iter::empty(), 0), None);
    }
}
