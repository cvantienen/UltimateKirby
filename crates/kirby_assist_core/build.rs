use std::collections::{BTreeMap, BTreeSet};
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    fighter_tables();
    recording_queries();
}

fn write_generated(name: &str, source: String) {
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(name);
    fs::write(path, source).expect("write generated Rust table");
}

fn table(path: &str, header: &str) -> String {
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(source.lines().next(), Some(header), "{path}");
    source
}

fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// Pinned skyline-smash d2ca90d constants. No parsing or allocation in battle.
fn fighter_tables() {
    let roster = table(
        "../../data/fighter_kinds.tsv",
        "kind\tid\tprofile_module\tsave_key\tdescription",
    );
    let mut kinds = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut constants = String::new();
    let mut profiles = String::from("fighter_profiles! {\n");
    for row in roster.lines().skip(1) {
        let [name, value, module, key, description] = fields(row);
        let id = hex(value);
        assert!(
            identifier(name) && kinds.insert(name) && ids.insert(id),
            "invalid fighter: {row}"
        );
        writeln!(
            constants,
            "#[doc = {description:?}] pub const {name}: i32 = {id};"
        )
        .unwrap();
        if module != "-" || key != "-" {
            assert!(
                identifier(module) && identifier(key) && keys.insert(key),
                "invalid profile: {row}"
            );
            writeln!(profiles, "{module}: {name}, {key:?};").unwrap();
        }
    }
    profiles.push_str("}\n");
    write_generated("fighter_kinds.rs", constants);
    write_generated("fighter_profiles.rs", profiles);

    let states = table(
        "../../data/fighter_states.tsv",
        "state\tid\trole\tfighters\tdescription",
    );
    let mut shared = String::new();
    let mut special = String::new();
    let mut groups = BTreeMap::<(&str, &str), Vec<&str>>::new();
    let mut seen = BTreeSet::new();
    for row in states.lines().skip(1) {
        let [name, value, role, owners, description] = fields(row);
        let id = hex(value);
        assert!(identifier(name), "invalid state: {row}");
        let target = if role == "shared" {
            &mut shared
        } else {
            &mut special
        };
        writeln!(
            target,
            "#[doc = {description:?}] pub const {name}: i32 = {id};"
        )
        .unwrap();
        if matches!(role, "shared" | "constant") {
            assert_eq!(owners, "-", "{row}");
            continue;
        }
        assert!(
            matches!(role, "inactive" | "forced" | "recovery"),
            "unknown role: {row}"
        );
        for owner in owners.split(',') {
            assert!(
                kinds.contains(owner) && seen.insert((owner, id, role)),
                "invalid state owner: {row}"
            );
            groups.entry((role, owner)).or_default().push(name);
        }
    }
    write_generated("shared_status.rs", shared);
    write_generated("fighter_status.rs", special);

    let mut lookup = String::new();
    for (role, function) in [
        ("inactive", "noncombat_status"),
        ("forced", "forced_status"),
        ("recovery", "recovery_status"),
    ] {
        writeln!(
            lookup,
            "pub(super) fn {function}(kind: i32, status: i32) -> bool {{ match kind {{"
        )
        .unwrap();
        for (&(group, owner), names) in &groups {
            if group == role {
                writeln!(
                    lookup,
                    "kind::{owner} => matches!(status, fs::{}),",
                    names.join(" | fs::")
                )
                .unwrap();
            }
        }
        lookup.push_str("_ => false, } }\n");
    }
    write_generated("kind_statuses.rs", lookup);
}

fn fields<const N: usize>(row: &str) -> [&str; N] {
    row.split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or_else(|_| panic!("expected {N} columns: {row}"))
}

fn hex(value: &str) -> i32 {
    i32::from_str_radix(value.trim_start_matches("0x"), 16).expect("native hexadecimal ID")
}

fn recording_queries() {
    let source = table(
        "../../tools/workbench_app/recording_queries.tsv",
        "id\tvariant\tname\ttype\tsince\targuments",
    );
    let mut variants = String::new();
    let mut value_types = vec![0u8]; // Zero is an invalid wire ID.
    for line in source.lines().skip(1) {
        let fields = fields::<6>(line);
        let id: u16 = fields[0].parse().expect("query ID");
        let kind: u8 = fields[3].parse().expect("query value type");
        assert_eq!(
            usize::from(id),
            value_types.len(),
            "query IDs must be contiguous"
        );
        assert!((1..=4).contains(&kind));
        writeln!(variants, "    {} = {id},", fields[1]).unwrap();
        value_types.push(kind);
    }
    assert!(value_types.len() > 1);
    let mut generated = format!(
        "#[derive(Clone, Copy, PartialEq, Eq)]\n#[repr(u16)]\npub enum Query {{\n{variants}}}\n\
         const TYPES: &[u8] = &{value_types:?};\n"
    );
    let sections = table(
        "../../tools/workbench_app/recording_sections.tsv",
        "id\tsection\tpayload_bytes\tlimit",
    );
    for (index, row) in sections.lines().skip(1).enumerate() {
        let [id, name, payload, limit] = fields(row);
        let id = id.parse::<u16>().expect("section ID");
        let payload = payload.parse::<usize>().expect("payload length");
        let limit = limit.parse::<usize>().expect("section limit");
        assert!(
            identifier(name) && usize::from(id) == index + 1 && payload > 0 && limit > 0,
            "{row}"
        );
        writeln!(generated, "pub const {name}: Section = Section {{ id: {id}, payload: {payload}, limit: {limit} }};").unwrap();
    }
    write_generated("recording_schema.rs", generated);
}
