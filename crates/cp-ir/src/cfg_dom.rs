//! Pure dominator analysis and irreducibility detection for [`ControlFlowGraph`].

use crate::cfg::{ControlFlowGraph, Terminator};
use std::collections::{BTreeSet, VecDeque};

/// Returns `true` if `cfg` contains an irreducible cycle (a cycle with multiple entries).
#[must_use]
pub fn is_irreducible(cfg: &ControlFlowGraph) -> bool {
    if cfg.blocks.is_empty() {
        return false;
    }
    let reachable = reachable_blocks(cfg, 0);
    let dom = compute_dominators(cfg, &reachable);
    for &u in &reachable {
        for v in successors(cfg.blocks[u].terminator) {
            if !dom[u].contains(&v) && can_reach(cfg, v, u) {
                return true;
            }
        }
    }
    false
}

fn successors(term: Terminator) -> Vec<usize> {
    match term {
        Terminator::Fallthrough(b) | Terminator::Jump(b) => vec![b.0],
        Terminator::Branch {
            taken, fallthrough, ..
        } => vec![taken.0, fallthrough.0],
        Terminator::Return => Vec::new(),
    }
}

fn reachable_blocks(cfg: &ControlFlowGraph, start: usize) -> BTreeSet<usize> {
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    if start < cfg.blocks.len() {
        visited.insert(start);
        queue.push_back(start);
    }
    while let Some(u) = queue.pop_front() {
        for v in successors(cfg.blocks[u].terminator) {
            if v < cfg.blocks.len() && visited.insert(v) {
                queue.push_back(v);
            }
        }
    }
    visited
}

fn can_reach(cfg: &ControlFlowGraph, start: usize, goal: usize) -> bool {
    reachable_blocks(cfg, start).contains(&goal)
}

fn compute_dominators(cfg: &ControlFlowGraph, reachable: &BTreeSet<usize>) -> Vec<BTreeSet<usize>> {
    let n = cfg.blocks.len();
    let preds = build_predecessors(cfg, reachable);
    let mut dom: Vec<BTreeSet<usize>> = (0..n).map(|_| reachable.clone()).collect();
    dom[0] = BTreeSet::from([0]);

    let mut changed = true;
    while changed {
        changed = false;
        for &b in reachable {
            if b == 0 || preds[b].is_empty() {
                continue;
            }
            let next = intersect_preds(&preds[b], &dom, b);
            if next != dom[b] {
                dom[b] = next;
                changed = true;
            }
        }
    }
    dom
}

fn build_predecessors(cfg: &ControlFlowGraph, reachable: &BTreeSet<usize>) -> Vec<Vec<usize>> {
    let mut preds = vec![Vec::new(); cfg.blocks.len()];
    for &u in reachable {
        for v in successors(cfg.blocks[u].terminator) {
            if v < preds.len() {
                preds[v].push(u);
            }
        }
    }
    preds
}

fn intersect_preds(preds: &[usize], dom: &[BTreeSet<usize>], block: usize) -> BTreeSet<usize> {
    let mut acc = dom[preds[0]].clone();
    for &p in &preds[1..] {
        acc.retain(|d| dom[p].contains(d));
    }
    acc.insert(block);
    acc
}
