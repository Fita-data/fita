//! The groups being built: union-find that also keeps the members of each
//! group, so constraints can look at every record of both sides of a join,
//! and the links that made each group.

use std::collections::HashMap;

use fita_core::{MatchLink, UnionFind};

use crate::Cluster;

/// Groups of record positions, joined one union at a time.
pub(crate) struct Groups {
    sets: UnionFind,
    /// Members of each group, stored at its root. Empty at other positions.
    members: Vec<Vec<usize>>,
    /// Links made, each with a record of its group.
    links: Vec<(usize, MatchLink)>,
}

impl Groups {
    /// `len` groups of one record each.
    pub(crate) fn new(len: usize) -> Self {
        Self {
            sets: UnionFind::new(len),
            members: (0..len).map(|index| vec![index]).collect(),
            links: Vec::new(),
        }
    }

    /// The root of the group of `record`.
    pub(crate) fn root(&mut self, record: usize) -> usize {
        self.sets.find(record)
    }

    /// The records of the group whose root is `root`.
    pub(crate) fn members(&self, root: usize) -> &[usize] {
        &self.members[root]
    }

    /// Joins the groups of `left` and `right`. Returns false when they were
    /// already one group.
    pub(crate) fn join(&mut self, left: usize, right: usize) -> bool {
        let (left, right) = (self.sets.find(left), self.sets.find(right));
        if !self.sets.union(left, right) {
            return false;
        }
        let root = self.sets.find(left);
        let absorbed = if root == left { right } else { left };
        let moved = std::mem::take(&mut self.members[absorbed]);
        self.members[root].extend(moved);
        true
    }

    /// Records `link`, made in the group of `record`.
    pub(crate) fn add_link(&mut self, record: usize, link: MatchLink) {
        self.links.push((record, link));
    }

    /// The groups as clusters, ordered by their first member, members
    /// ascending.
    pub(crate) fn into_clusters(mut self) -> Vec<Cluster> {
        let mut cluster_of_root: HashMap<usize, usize> = HashMap::new();
        let mut clusters: Vec<Cluster> = Vec::new();
        for index in 0..self.members.len() {
            let root = self.sets.find(index);
            let position = *cluster_of_root.entry(root).or_insert_with(|| {
                clusters.push(Cluster {
                    members: Vec::new(),
                    links: Vec::new(),
                });
                clusters.len() - 1
            });
            clusters[position].members.push(index);
        }
        for (record, link) in std::mem::take(&mut self.links) {
            let position = cluster_of_root[&self.sets.find(record)];
            clusters[position].links.push(link);
        }
        clusters
    }
}
