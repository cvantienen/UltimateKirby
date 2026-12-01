use kirby_assist_core::telemetry::{self, Field};
use serde_json::{json, Value};

fn fields(fields: &[Field]) -> Vec<Value> {
    fields.iter().enumerate().map(|(index, field)| json!({
        "index": index, "name": field.name, "kind": format!("{:?}", field.kind),
        "source": field.source,
    })).collect()
}

fn main() {
    use kirby_assist_core::{action_owner::Owner, diagnostics::modes::bit};
    let owners = [Owner::Safety, Owner::Safety, Owner::Safety, Owner::Safety,
        Owner::OptionRead, Owner::Ledge, Owner::RollRead, Owner::Trip, Owner::Fair,
        Owner::Trump, Owner::Defense, Owner::Turbo, Owner::Posture, Owner::OutOfShield,
        Owner::GrabDodge, Owner::Reflect, Owner::Counter, Owner::Spacing];
    let features: Vec<_> = telemetry::POLICY_FIELDS[16..16 + telemetry::POLICY_FEATURE_COUNT]
        .iter().enumerate().map(|(index, field)| json!({
            "label": field.name.replace('_', " "), "configured_index": 16 + index,
            "owner": bit(owners[index]).to_string(),
            "safety": (index < 4).then(|| (1u32 << index).to_string()),
        })).collect();
    println!("{}", serde_json::to_string_pretty(&json!({
        "field_count": telemetry::FIELD_COUNT,
        "object": fields(&telemetry::FIELDS),
        "attack": fields(&telemetry::ATTACK_FIELDS),
        "input": fields(&telemetry::INPUT_FIELDS),
        "policy": fields(&telemetry::POLICY_FIELDS),
        "feature": fields(&telemetry::FEATURE_FIELDS),
        "extended_object": fields(&telemetry::EXTENDED_OBJECT_FIELDS),
        "feature_group_start": telemetry::FEATURE_GROUP_START,
        "extended_object_group": telemetry::EXTENDED_OBJECT_GROUP,
        "features": features,
    })).unwrap());
}
