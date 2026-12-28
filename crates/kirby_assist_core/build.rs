use std::collections::{BTreeMap, BTreeSet};
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    fighter_tables();
    fighter_settings();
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
    let roster =
        table("../game_reader_api/schema/fighter_kinds.tsv", "kind\tid\tdescription");
    let mut kinds = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut profiles = String::from("fighter_profiles! {\n");
    for row in roster.lines().skip(1) {
        let [name, value, _] = fields(row);
        let id = hex(value);
        assert!(identifier(name) && kinds.insert(name) && ids.insert(id), "invalid fighter: {row}");
    }
    let mapping = table("resources/fighter_profiles.tsv", "kind\tprofile_module\tsave_key");
    let mut registered = BTreeSet::new();
    for row in mapping.lines().skip(1) {
        let [name, module, key] = fields(row);
        assert!(kinds.contains(name) && registered.insert(name) && identifier(module)
            && identifier(key) && keys.insert(key), "invalid profile: {row}");
        writeln!(profiles, "{module}: {name}, {key:?};").unwrap();
    }
    profiles.push_str("}\n");
    write_generated("fighter_profiles.rs", profiles);

    let states = table("../game_reader_api/schema/fighter_states.tsv", "state\tid\trole\tfighters\tdescription");
    let mut groups = BTreeMap::<(&str, &str), Vec<&str>>::new();
    let mut seen = BTreeSet::new();
    for row in states.lines().skip(1) {
        let [name, value, role, owners, _] = fields(row);
        let id = hex(value);
        assert!(identifier(name), "invalid state: {row}");
        if matches!(role, "shared" | "constant") {
            assert_eq!(owners, "-", "{row}");
            continue;
        }
        assert!(matches!(role, "inactive" | "forced" | "recovery"), "unknown role: {row}");
        for owner in owners.split(',') {
            assert!(
                kinds.contains(owner) && seen.insert((owner, id, role)),
                "invalid state owner: {row}"
            );
            groups.entry((role, owner)).or_default().push(name);
        }
    }

    let mut lookup = String::new();
    for (role, function) in [
        ("inactive", "noncombat_status"),
        ("forced", "forced_status"),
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

// Menu IDs are persistent. New settings append to the table.
fn fighter_settings() {
    let source = table(
        "resources/fighter_settings.tsv",
        "index\tfield\tkey\tsection\tscope\tformat\tdefault\tmin\tmax\tstep\tlabel\thint",
    );
    let mut keys = BTreeSet::new();
    let mut settings = String::from("fields! {\n");
    for (index, row) in source.lines().skip(1).enumerate() {
        let [id, field, key, section, scope, format, default, min, max, step, label, hint] =
            fields(row);
        assert_eq!(id.parse::<usize>().unwrap(), index, "unstable setting ID: {row}");
        assert!(
            [field, key, section, scope, format].into_iter().all(identifier)
                && keys.insert(key)
                && !label.is_empty()
                && !hint.is_empty(),
            "{row}"
        );
        let [min, max, step] = [min, max, step].map(|v| v.parse::<f32>().expect("setting bound"));
        assert!(
            [min, max, step].into_iter().all(f32::is_finite) && min < max && step > 0.,
            "{row}"
        );
        if format == "Switch" {
            assert_eq!((min, max, step), (0., 1., 1.), "{row}");
        }
        let value = if default == "policy" {
            format!("base::{field}")
        } else {
            let value = default.parse::<f32>().expect("setting default");
            if matches!(format, "Switch" | "Choice") {
                assert!(value.fract() == 0., "non-integral default: {row}");
            }
            // Zero selects the fighter-specific fallback for grab reach.
            assert!(
                (min..=max).contains(&value)
                    || value == 0. && key == "grab_range",
                "{row}"
            );
            format!("{value:?}")
        };
        writeln!(settings, "{field}: {key:?}, {section}, {scope}, {format}, {value}, ({min:?}, {max:?}, {step:?}) => ({label:?}, {hint:?}),").unwrap();
    }
    settings.push_str("}\n");
    write_generated("fighter_settings.rs", settings);
}
