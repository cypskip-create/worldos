use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::{EntityRecord, EpistemicStatus};

/// Single entity overlay mutation stored in a child world's `entity_versions` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityDelta {
    pub entity_id: Uuid,
    pub is_tombstone: bool,
    pub record: Option<EntityRecord>,
}

/// Structured diff between two resolved world states (World A -> World B).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldDiff {
    pub world_a_id: Uuid,
    pub world_b_id: Uuid,
    pub added_entities: Vec<EntityRecord>,
    pub removed_entity_ids: Vec<Uuid>,
    pub modified_entities: Vec<EntityFieldChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityFieldChange {
    pub entity_id: Uuid,
    pub display_name_before: String,
    pub display_name_after: String,
    pub epistemic_before: EpistemicStatus,
    pub epistemic_after: EpistemicStatus,
    pub attributes_before: serde_json::Value,
    pub attributes_after: serde_json::Value,
}

/// Pure Copy-on-Write entity resolver.
/// Given a base entity map (from an ancestor snapshot) and ordered delta layers
/// from ancestor -> child branch, computes the effective entity map in O(deltas).
pub fn resolve_branch_entities(
    base_entities: &BTreeMap<Uuid, EntityRecord>,
    branch_layers: &[Vec<EntityDelta>],
) -> BTreeMap<Uuid, EntityRecord> {
    let mut effective = base_entities.clone();
    for layer in branch_layers {
        for delta in layer {
            if delta.is_tombstone {
                effective.remove(&delta.entity_id);
            } else if let Some(ref rec) = delta.record {
                effective.insert(delta.entity_id, rec.clone());
            }
        }
    }
    effective
}

/// Computes a deterministic structural, parametric, and epistemic diff between two resolved worlds.
pub fn diff_resolved_entities(
    world_a_id: Uuid,
    entities_a: &BTreeMap<Uuid, EntityRecord>,
    world_b_id: Uuid,
    entities_b: &BTreeMap<Uuid, EntityRecord>,
) -> WorldDiff {
    let mut added_entities = Vec::new();
    let mut removed_entity_ids = Vec::new();
    let mut modified_entities = Vec::new();

    for (id, rec_b) in entities_b {
        match entities_a.get(id) {
            None => added_entities.push(rec_b.clone()),
            Some(rec_a) => {
                if rec_a.display_name != rec_b.display_name
                    || rec_a.epistemic_status != rec_b.epistemic_status
                    || rec_a.attributes != rec_b.attributes
                {
                    modified_entities.push(EntityFieldChange {
                        entity_id: *id,
                        display_name_before: rec_a.display_name.clone(),
                        display_name_after: rec_b.display_name.clone(),
                        epistemic_before: rec_a.epistemic_status,
                        epistemic_after: rec_b.epistemic_status,
                        attributes_before: rec_a.attributes.clone(),
                        attributes_after: rec_b.attributes.clone(),
                    });
                }
            }
        }
    }

    for id in entities_a.keys() {
        if !entities_b.contains_key(id) {
            removed_entity_ids.push(*id);
        }
    }

    WorldDiff {
        world_a_id,
        world_b_id,
        added_entities,
        removed_entity_ids,
        modified_entities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use worldos_domain::EntityType;

    fn sample_entity(id: u128, name: &str, status: EpistemicStatus, tax: f64) -> EntityRecord {
        EntityRecord {
            entity_id: Uuid::from_u128(id),
            entity_type: EntityType::Government,
            display_name: name.into(),
            external_codes: BTreeMap::new(),
            epistemic_status: status,
            provenance_id: Uuid::from_u128(999),
            attributes: json!({ "corporate_tax_rate": tax }),
        }
    }

    #[test]
    fn cow_resolver_applies_overrides_additions_and_tombstones_without_mutating_parent() {
        let mut base = BTreeMap::new();
        let e1 = sample_entity(1, "Treasury", EpistemicStatus::VerifiedObservation, 0.25);
        let e2 = sample_entity(2, "Legacy Agency", EpistemicStatus::VerifiedObservation, 0.0);
        base.insert(e1.entity_id, e1.clone());
        base.insert(e2.entity_id, e2.clone());

        let e1_mod = sample_entity(1, "Treasury", EpistemicStatus::UserAssumption, 0.35);
        let e3_new = sample_entity(3, "SME Relief Fund", EpistemicStatus::Hypothetical, 0.0);

        let child_layer = vec![
            EntityDelta {
                entity_id: e1.entity_id,
                is_tombstone: false,
                record: Some(e1_mod.clone()),
            },
            EntityDelta {
                entity_id: e2.entity_id,
                is_tombstone: true,
                record: None,
            },
            EntityDelta {
                entity_id: e3_new.entity_id,
                is_tombstone: false,
                record: Some(e3_new.clone()),
            },
        ];

        let resolved = resolve_branch_entities(&base, &[child_layer]);

        // Parent remains untouched.
        assert_eq!(base.len(), 2);
        assert!(base.contains_key(&e2.entity_id));

        // Child has override + addition and excludes tombstoned entity.
        assert_eq!(resolved.len(), 2);
        assert!(!resolved.contains_key(&e2.entity_id));
        assert_eq!(resolved[&e1.entity_id].epistemic_status, EpistemicStatus::UserAssumption);
        assert!(resolved.contains_key(&e3_new.entity_id));

        let diff = diff_resolved_entities(Uuid::from_u128(10), &base, Uuid::from_u128(20), &resolved);
        assert_eq!(diff.added_entities.len(), 1);
        assert_eq!(diff.removed_entity_ids, vec![e2.entity_id]);
        assert_eq!(diff.modified_entities.len(), 1);
        assert_eq!(diff.modified_entities[0].epistemic_before, EpistemicStatus::VerifiedObservation);
        assert_eq!(diff.modified_entities[0].epistemic_after, EpistemicStatus::UserAssumption);
    }
}
