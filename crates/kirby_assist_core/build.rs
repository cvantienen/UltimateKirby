use std::collections::{BTreeMap, BTreeSet};
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    fighter_tables();
    native_ids();
    fighter_settings();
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
    let roster =
        table("../../data/fighter_kinds.tsv", "kind\tid\tprofile_module\tsave_key\tdescription");
    let mut kinds = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut constants = String::new();
    let mut profiles = String::from("fighter_profiles! {\n");
    for row in roster.lines().skip(1) {
        let [name, value, module, key, description] = fields(row);
        let id = hex(value);
        assert!(identifier(name) && kinds.insert(name) && ids.insert(id), "invalid fighter: {row}");
        writeln!(constants, "#[doc = {description:?}] pub const {name}: i32 = {id};").unwrap();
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

    let states = table("../../data/fighter_states.tsv", "state\tid\trole\tfighters\tdescription");
    let mut shared = String::new();
    let mut special = String::new();
    let mut groups = BTreeMap::<(&str, &str), Vec<&str>>::new();
    let mut seen = BTreeSet::new();
    for row in states.lines().skip(1) {
        let [name, value, role, owners, description] = fields(row);
        let id = hex(value);
        assert!(identifier(name), "invalid state: {row}");
        let target = if role == "shared" { &mut shared } else { &mut special };
        writeln!(target, "#[doc = {description:?}] pub const {name}: i32 = {id};").unwrap();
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

// Read-only skyline-smash d2ca90d selectors. IDs are local to each group.
fn native_ids() {
    let source = table("../../data/native_ids.tsv", "group\tname\tid\tdescription");
    let mut modules = BTreeMap::<&str, String>::new();
    let mut ids = BTreeSet::new();
    for row in source.lines().skip(1) {
        let [group, name, value, description] = fields(row);
        let ty = match group {
            "ground_touch" => "u32",
            "transition_terms" | "work_ids" => "i32",
            _ => panic!("unknown native ID group: {row}"),
        };
        let id = hex(value);
        assert!(identifier(name) && id >= 0 && ids.insert((group, id)), "{row}");
        let out = modules.entry(group).or_default();
        writeln!(out, "#[doc = {description:?}] pub const {name}: {ty} = {id};").unwrap();
    }
    assert_eq!(modules.len(), 3, "missing native ID group");
    for (group, source) in modules {
        write_generated(&format!("{group}.rs"), source);
    }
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
        "../../data/fighter_settings.tsv",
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

fn recording_queries() {
    let source = table(
        "../../tools/workbench_app/recording_queries.tsv",
        "id\tvariant\tname\ttype\tsince\targuments\treader_fallback",
    );
    let mut variants = String::new();
    let mut readers = String::new();
    let mut value_types = vec![0u8]; // Zero is an invalid wire ID.
    for line in source.lines().skip(1) {
        let [id, variant, name, kind, _, args, fallback] = fields(line);
        let id: u16 = id.parse().expect("query ID");
        let kind: u8 = kind.parse().expect("query value type");
        assert_eq!(usize::from(id), value_types.len(), "query IDs must be contiguous");
        assert!((1..=4).contains(&kind));
        assert!(identifier(name) && identifier(variant), "{line}");
        writeln!(variants, "    {variant} = {id},").unwrap();
        value_types.push(kind);
        // Only generate direct scalar reads. A dash leaves the query to its adapter.
        let reader = match (kind, fallback) {
            (_, "-") => continue,
            (1, "true" | "false") => "bool",
            (2, "-1" | "0") => "signed",
            (3, "max") => "integer",
            (4, "nan") => "float",
            _ => panic!("invalid reader fallback: {line}"),
        };
        write!(readers, "{reader}_query!({name}, {variant}").unwrap();
        if kind <= 2 {
            write!(readers, ", {fallback}").unwrap();
        }
        if args != "-" {
            for arg in args.split(',') {
                let (key, ty) = arg.split_once(':').expect("query argument");
                assert!(identifier(key) && matches!(ty, "bool" | "u32" | "u64" | "i32"), "{line}");
                write!(readers, ", {key}: {ty}").unwrap();
            }
        }
        readers.push_str(");\n");
    }
    assert!(value_types.len() > 1);
    let mut generated = format!(
        "#[derive(Clone, Copy, PartialEq, Eq)]\n#[repr(u16)]\npub enum Query {{\n{variants}}}\n\
         const TYPES: &[u8] = &{value_types:?};\n"
    );
    writeln!(
        generated,
        "#[macro_export] macro_rules! standard_recording_queries {{ () => {{ {readers} }} }}"
    )
    .unwrap();
    let sections = table(
        "../../tools/workbench_app/recording_sections.tsv",
        "id\tsection\tpayload_bytes\tlimit\tfixed_fields",
    );
    for (index, row) in sections.lines().skip(1).enumerate() {
        let [id, name, payload, limit, layout] = fields(row);
        let id = id.parse::<u16>().expect("section ID");
        let payload = payload.parse::<usize>().expect("payload length");
        let limit = limit.parse::<usize>().expect("section limit");
        assert!(
            identifier(name) && usize::from(id) == index + 1 && payload > 0 && limit > 0,
            "{row}"
        );
        section_writer(&mut generated, name, payload, layout);
        writeln!(generated, "pub const {name}: Section = Section {{ id: {id}, payload: {payload}, limit: {limit} }};").unwrap();
    }
    // Named skyline-smash d2ca90d weapon selectors only. Instance columns
    // follow common work. Status columns start at their typed status bases.
    // Dashes skip holes. A reused status work ID requires an exact status.
    let weapons = table(
        "../../tools/workbench_app/recording_weapon_fields.tsv",
        "kind\tweapon\tstatus\tfloats\tints\tflags",
    );
    generated.push_str("pub fn weapon_work_ids(kind: i32, status: Option<i32>) -> &'static [i32] { match (kind, status) {\n");
    let mut seen = BTreeSet::new();
    for row in weapons.lines().skip(1) {
        let [kind, _, scope, floats, ints, flags] = fields(row);
        let kind = kind.parse::<i32>().expect("weapon kind");
        let (pattern, bases) = if scope == "instance" {
            assert!(seen.insert((kind, None)));
            (String::from("None"), [3, 0x1000000a, 0x20000006])
        } else {
            let mut states = Vec::new();
            for state in scope.split(',') {
                let value = state.parse::<i32>().expect("weapon status");
                assert!(value >= 0 && seen.insert((kind, Some(value))));
                states.push(value);
            }
            states.sort_unstable();
            let last = *states.last().expect("weapon status");
            let pattern = if last - states[0] == states.len() as i32 - 1 {
                format!("{}..={last}", states[0])
            } else {
                states.iter().map(i32::to_string).collect::<Vec<_>>().join(" | ")
            };
            (format!("Some({pattern})"), [0x1000000, 0x11000000, 0x21000000])
        };
        let mut ids = Vec::new();
        for (base, names) in bases.into_iter().zip([floats, ints, flags]) {
            for (index, name) in names.split(',').enumerate() {
                assert!(index < 128 && !name.is_empty());
                if name != "-" {
                    ids.push(base + index as i32);
                }
            }
        }
        writeln!(generated, "({kind}, {pattern}) => &{ids:?},").unwrap();
    }
    generated.push_str("_ => &[], } }\n");
    write_generated("recording_schema.rs", generated);
}

// Controller states and compact query arguments follow their fixed prefixes.
fn section_writer(out: &mut String, name: &str, payload: usize, layout: &str) {
    let mut row = String::new();
    for word in name.split('_') {
        row.push_str(&word[..1]);
        row.push_str(&word[1..].to_ascii_lowercase());
    }
    row.push_str("Row");
    let mut bytes = 0;
    let mut body = String::new();
    writeln!(out, "pub struct {row} {{").unwrap();
    for field in layout.split_whitespace() {
        let (key, ty) = field.split_once(':').expect("section field");
        assert!(identifier(key), "{field}");
        let (scalar, count) = match ty.split_once('[') {
            None => (ty, 1),
            Some((scalar, n)) => (scalar, n.strip_suffix(']').unwrap().parse::<usize>().unwrap()),
        };
        let width = match scalar {
            "u8" => 1, "u16" => 2, "u32" | "i32" | "f32" => 4, "u64" => 8,
            _ => panic!("unknown field type: {field}"),
        };
        assert!(count > 0 && count <= payload, "{field}");
        bytes += count * width;
        if scalar == ty {
            writeln!(out, "pub {key}: {scalar},").unwrap();
            writeln!(body, "out.extend_from_slice(&self.{key}.to_le_bytes());").unwrap();
        } else {
            writeln!(out, "pub {key}: [{scalar}; {count}],").unwrap();
            writeln!(body, "for v in self.{key} {{ out.extend_from_slice(&v.to_le_bytes()); }}").unwrap();
        }
    }
    assert_eq!(bytes, payload, "wrong fixed length for {name}");
    let (extra, length) = if matches!(name, "CONTROLLER" | "COMPACT_QUERY") {
        (", extra: usize", "extra")
    } else { ("", "0") };
    writeln!(out, "}} impl {row} {{ pub fn write(self, out: &mut Vec<u8>{extra}) {{").unwrap();
    writeln!(out, "{name}.write_header(out, {length});\n{body}}} }}").unwrap();
}
