//! Step 4, golden records: one per cluster, with the values survivorship
//! chooses.

use std::collections::BTreeMap;

use fita_config::Domain;
use fita_core::{IdError, MasterId, MasterRecord, NormalizedRecord, Strategy};
use fita_match::Cluster;

/// The golden records of a run and how their members were joined.
pub(crate) struct Golden {
    /// One per cluster, in cluster order.
    pub masters: Vec<MasterRecord>,
    /// Links between their members.
    pub links: usize,
    /// The links counted by the rule that made them.
    pub links_by_rule: BTreeMap<String, u64>,
    /// Golden records with more than one member.
    pub merged: usize,
}

/// Builds the golden records of `domain` from `clusters` of `records`, with
/// the survivorship `strategies` of each attribute.
pub(crate) fn build(
    domain: &Domain,
    clusters: Vec<Cluster>,
    records: &[NormalizedRecord],
    strategies: &BTreeMap<String, Vec<Strategy>>,
) -> Result<Golden, IdError> {
    let attributes: Vec<String> = domain.attributes.iter().map(|a| a.name.clone()).collect();
    let mut golden = Golden {
        masters: Vec::with_capacity(clusters.len()),
        links: 0,
        links_by_rule: BTreeMap::new(),
        merged: 0,
    };
    for (position, cluster) in clusters.into_iter().enumerate() {
        let members: Vec<&NormalizedRecord> = cluster
            .members
            .iter()
            .map(|&index| &records[index])
            .collect();
        if members.len() > 1 {
            golden.merged += 1;
        }
        golden.links += cluster.links.len();
        for link in &cluster.links {
            *golden.links_by_rule.entry(link.rule.clone()).or_default() += 1;
        }
        golden.masters.push(MasterRecord {
            id: master_id(domain, position)?,
            domain: domain.name.clone(),
            members: members.iter().map(|record| record.key.clone()).collect(),
            links: cluster.links,
            values: fita_survive::survive(&members, &attributes, strategies),
        });
    }
    Ok(golden)
}

/// Id of the golden record at `position` (starting at 0) in this run.
fn master_id(domain: &Domain, position: usize) -> Result<MasterId, IdError> {
    let number = u64::try_from(position).map_or(u64::MAX, |n| n.saturating_add(1));
    MasterId::new(&domain.prefix, number)
}
