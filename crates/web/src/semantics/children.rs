// `longest_increasing_subsequence` and `plan_children` are ported from flutter/flutter
// engine/src/flutter/lib/web_ui/lib/src/engine/semantics/semantics.dart (`longestIncreasingSubsequence`,
// `SemanticsObject.updateChildren`), and the tests from test/engine/semantics/semantics_test.dart
// (`longestIncreasingSubsequence` group) @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The
// Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! How a node's child elements change between two child lists, decided without the DOM: which children leave, and
//! which move or arrive (and before whom), keeping the longest run of children that did not move still, so that
//! assistive technologies tracking those elements keep their place.

use gpui::accesskit::NodeId;

/// `updateChildren`'s decision: children to detach, then elements to (re)insert, walking the new list from its end,
/// each before the element after it (`None`: appended).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChildrenPlan {
    pub detach: Vec<NodeId>,
    pub insert: Vec<(NodeId, Option<NodeId>)>,
}

/// Problem: child nodes have been added, removed, and/or reordered. On the web, many assistive technologies cannot
/// track DOM elements moving around, losing focus. The best approach is to try to keep child elements as stable as
/// possible.
///
/// Solution: find all common elements in both lists and record their indices in the old list. The longest increasing
/// subsequence provides the longest chain of semantics nodes that didn't move relative to each other. Those nodes are
/// kept stationary, while all others are moved/inserted/deleted around them.
pub fn plan_children(previous: &[NodeId], next: &[NodeId]) -> ChildrenPlan {
    // Trivial cases: remove all children, or populate an empty container.
    if next.is_empty() {
        return ChildrenPlan {
            detach: previous.to_vec(),
            insert: Vec::new(),
        };
    }
    if previous.is_empty() {
        return ChildrenPlan {
            detach: Vec::new(),
            insert: next.iter().map(|id| (*id, None)).collect(),
        };
    }
    // Indices into the old child list pointing at children that also exist in the new child list.
    let mut intersection_indices_old = Vec::new();
    let min_length = previous.len().min(next.len());
    let mut new_index = 0;
    // Scan forward until first discrepancy.
    while new_index < min_length && previous[new_index] == next[new_index] {
        intersection_indices_old.push(new_index);
        new_index += 1;
    }
    // Trivial case: child lists are identical both in length and order => do nothing.
    if previous.len() == next.len() && new_index == next.len() {
        return ChildrenPlan::default();
    }
    for id in &next[new_index..] {
        if let Some(old_index) = previous.iter().position(|old| old == id) {
            intersection_indices_old.push(old_index);
        }
    }
    // The longest sub-sequence in the old list maximizes the number of children that do not need to be moved.
    let stationary_ids: Vec<NodeId> = longest_increasing_subsequence(&intersection_indices_old)
        .into_iter()
        .map(|index| previous[intersection_indices_old[index]])
        .collect();
    // Remove children that are no longer in the list.
    let detach = (0..previous.len())
        .filter(|index| !intersection_indices_old.contains(index))
        .map(|index| previous[index])
        .collect();
    let mut insert = Vec::new();
    let mut ref_node = None;
    for id in next.iter().rev() {
        if !stationary_ids.contains(id) {
            insert.push((*id, ref_node));
        }
        ref_node = Some(*id);
    }
    ChildrenPlan { detach, insert }
}

/// Computes the longest increasing subsequence (<http://en.wikipedia.org/wiki/Longest_increasing_subsequence>).
///
/// Returns list of indices (rather than values) into `list`. Complexity: n*log(n).
pub fn longest_increasing_subsequence<T: Ord>(list: &[T]) -> Vec<usize> {
    let mut predecessors = Vec::with_capacity(list.len());
    let mut mins = vec![0];
    let mut longest = 0;
    for (i, elem) in list.iter().enumerate() {
        // Binary search for the largest positive `j ≤ longest` such that `list[mins[j]] < list[i]`.
        let mut lo = 1;
        let mut hi = longest;
        while lo <= hi {
            let mid = (lo + hi) / 2;
            if list[mins[mid]] < *elem {
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        // After searching, `lo` is 1 greater than the length of the longest prefix of `list[i]`.
        let expansion_index = lo;
        // The predecessor of `list[i]` is the last index of the subsequence of length `newLongest - 1`.
        predecessors.push(mins[expansion_index - 1]);
        if expansion_index >= mins.len() {
            mins.push(i);
        } else {
            mins[expansion_index] = i;
        }
        if expansion_index > longest {
            // Record the longest subsequence found so far.
            longest = expansion_index;
        }
    }
    // Reconstruct the longest subsequence.
    let mut seq = vec![0; longest];
    let mut k = mins[longest];
    for slot in seq.iter_mut().rev() {
        *slot = k;
        k = predecessors[k];
    }
    seq
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flutter's `longestIncreasingSubsequence` group: each row's list and the indices of its subsequence.
    #[test]
    fn longest_increasing_subsequence_rows() {
        let rows: [(&str, Vec<i64>, Vec<usize>); 5] = [
            ("trivial case", vec![], vec![]),
            ("longest in the middle", vec![10, 1, 2, 3, 0], vec![1, 2, 3]),
            ("longest at head", vec![1, 2, 3, 0], vec![0, 1, 2]),
            ("longest at tail", vec![10, 1, 2, 3], vec![1, 2, 3]),
            (
                "longest in a jagged pattern",
                vec![0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5],
                vec![0, 1, 3, 5, 7, 9],
            ),
        ];
        for (name, list, expected) in rows {
            assert_eq!(longest_increasing_subsequence(&list), expected, "{name}");
        }
        for count in 0..100 {
            let up: Vec<i64> = (0..count).map(|i| 10 * i).collect();
            let indices: Vec<usize> = (0..count as usize).collect();
            assert_eq!(
                longest_increasing_subsequence(&up),
                indices,
                "fully sorted up, {count}"
            );
        }
        for count in 1..100 {
            let down: Vec<i64> = (0..count).map(|i| 10 * (count - i)).collect();
            assert_eq!(
                longest_increasing_subsequence(&down),
                vec![count as usize - 1],
                "fully sorted down, {count}"
            );
        }
    }

    /// `updateChildren` cases: (name, previous children, next children, detached, inserted (id, before)).
    #[test]
    fn children_plans() {
        let n = NodeId;
        type Row = (
            &'static str,
            Vec<NodeId>,
            Vec<NodeId>,
            Vec<NodeId>,
            Vec<(NodeId, Option<NodeId>)>,
        );
        let rows: [Row; 6] = [
            (
                "first children: appended in order",
                vec![],
                vec![n(1), n(2)],
                vec![],
                vec![(n(1), None), (n(2), None)],
            ),
            (
                "all removed",
                vec![n(1), n(2)],
                vec![],
                vec![n(1), n(2)],
                vec![],
            ),
            (
                "unchanged: nothing",
                vec![n(1), n(2)],
                vec![n(1), n(2)],
                vec![],
                vec![],
            ),
            (
                "appended at the end",
                vec![n(1)],
                vec![n(1), n(2)],
                vec![],
                vec![(n(2), None)],
            ),
            (
                "one removed from the middle",
                vec![n(1), n(2), n(3)],
                vec![n(1), n(3)],
                vec![n(2)],
                vec![],
            ),
            (
                "swapped: the last moves before the first, which stays",
                vec![n(1), n(2)],
                vec![n(2), n(1)],
                vec![],
                vec![(n(2), Some(n(1)))],
            ),
        ];
        for (name, previous, next, detach, insert) in rows {
            assert_eq!(
                plan_children(&previous, &next),
                ChildrenPlan { detach, insert },
                "{name}"
            );
        }
    }
}
