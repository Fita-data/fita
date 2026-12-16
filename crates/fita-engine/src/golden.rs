//! Step 4, golden records: one per cluster, with the values survivorship
//! chooses, written to the store as they are built so they are never all in
//! memory.

use std::collections::BTreeMap;

use fita_config::Domain;
use fita_core::{MasterId, MasterRecord, RecordView, RunWriter, StoreError, StoredLink, Strategy};
use fita_match::Cluster;
use rayon::prelude::*;

use crate::links;

/// Golden records built and written at a time.
const CHUNK: usize = 4_096;

/// What building the golden records of a run found.
pub(crate) struct Golden {
    /// Golden records built.
    pub masters: usize,
    /// Links between their members.
    pub links: usize,
    /// The links counted by the rule that made them.
    pub links_by_rule: BTreeMap<String, u64>,
    /// Golden records with more than one member.
    pub merged: usize,
    /// The links of every golden record, for `fita explain`.
    pub stored: Vec<StoredLink>,
}

/// Builds the golden records of `domain` from `clusters` of `records`, with
/// the survivorship `strategies` of each attribute, and writes them to
/// `writer` in cluster order; `ids` has the id of each cluster, in order.
/// Survivorship runs in parallel, a chunk at a time; the order and the
/// result do not depend on the number of threads.
pub(crate) fn build<R: RecordView + Sync>(
    domain: &Domain,
    clusters: Vec<Cluster>,
    ids: Vec<MasterId>,
    records: &[R],
    strategies: &BTreeMap<String, Vec<Strategy>>,
    writer: &mut dyn RunWriter,
    pool: &Option<rayon::ThreadPool>,
) -> Result<Golden, StoreError> {
    let attributes: Vec<String> = domain.all_attributes().map(|a| a.name.clone()).collect();
    let parents: BTreeMap<String, String> = domain
        .derived
        .iter()
        .filter_map(|a| Some((a.name.clone(), a.derived_from.clone()?)))
        .collect();
    let mut golden = Golden {
        masters: 0,
        links: 0,
        links_by_rule: BTreeMap::new(),
        merged: 0,
        stored: Vec::new(),
    };
    let mut left = clusters.into_iter().zip(ids);
    loop {
        let chunk: Vec<(Cluster, MasterId)> = left.by_ref().take(CHUNK).collect();
        if chunk.is_empty() {
            break;
        }
        let masters: Vec<MasterRecord> = crate::run_parallel(pool, || {
            chunk
                .into_par_iter()
                .map(|(cluster, id)| {
                    let members: Vec<&R> = cluster
                        .members
                        .iter()
                        .map(|&index| &records[index])
                        .collect();
                    MasterRecord {
                        id,
                        domain: domain.name.clone(),
                        members: members.iter().map(|record| record.key().clone()).collect(),
                        values: fita_survive::survive_with_parents(
                            &members,
                            &attributes,
                            &parents,
                            strategies,
                        ),
                        links: cluster.links,
                    }
                })
                .collect()
        });
        for master in &masters {
            if master.members.len() > 1 {
                golden.merged += 1;
            }
            golden.links += master.links.len();
            for link in &master.links {
                *golden.links_by_rule.entry(link.rule.clone()).or_default() += 1;
            }
        }
        golden.masters += masters.len();
        golden.stored.extend(links::stored_links(&masters));
        writer.master_records(&masters)?;
    }
    Ok(golden)
}
