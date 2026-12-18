use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    let schema = "../../tools/workbench_app/recording_queries.tsv";
    println!("cargo:rerun-if-changed={schema}");
    let source = fs::read_to_string(schema).expect("read recording query schema");
    let mut variants = String::new();
    let mut value_types = vec![0u8]; // Zero is an invalid wire ID.
    for line in source.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 6, "invalid recording query row: {line}");
        let id: u16 = fields[0].parse().expect("query ID");
        let kind: u8 = fields[3].parse().expect("query value type");
        assert_eq!(usize::from(id), value_types.len(), "query IDs must be contiguous");
        assert!((1..=4).contains(&kind));
        writeln!(variants, "    {} = {id},", fields[1]).unwrap();
        value_types.push(kind);
    }
    assert!(value_types.len() > 1);
    let generated = format!(
        "#[derive(Clone, Copy, PartialEq, Eq)]\n#[repr(u16)]\npub enum Query {{\n{variants}}}\n\
         const TYPES: &[u8] = &{value_types:?};\n"
    );
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("recording_schema.rs");
    fs::write(output, generated).expect("write recording query bindings");
}
