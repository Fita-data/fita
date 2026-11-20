//! Disjoint sets: starting apart, joining, and compressing long chains.

use fita_core::UnionFind;

#[test]
fn starts_with_singletons() {
    let mut sets = UnionFind::new(3);
    assert_eq!((sets.find(0), sets.find(1), sets.find(2)), (0, 1, 2));
}

#[test]
fn joins_and_reports_redundant_unions() {
    let mut sets = UnionFind::new(5);
    assert!(sets.union(0, 1));
    assert!(sets.union(3, 4));
    assert!(sets.union(1, 4));
    assert!(!sets.union(0, 3));
    assert_eq!(sets.find(0), sets.find(4));
    assert_ne!(sets.find(0), sets.find(2));
}

#[test]
fn long_chains_compress() {
    let mut sets = UnionFind::new(1000);
    for i in 1..1000 {
        sets.union(i - 1, i);
    }
    let root = sets.find(999);
    assert!((0..1000).all(|i| sets.find(i) == root));
}
