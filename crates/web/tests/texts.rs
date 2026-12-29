//! The pages and `locales/strings.toml` have to agree on what texts exist.

use std::{collections::BTreeSet, fs, path::Path};

fn sources(dir: &Path, out: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else {
            out.push_str(&fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn every_text_used_exists_and_every_text_is_used() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut source = String::new();
    sources(&root.join("src"), &mut source);
    let file = fs::read_to_string(root.join("../../locales/strings.toml")).unwrap();
    let table: toml::Table = toml::from_str(&file).unwrap();
    let known: BTreeSet<String> = table
        .iter()
        .flat_map(|(g, v)| {
            v.as_table()
                .unwrap()
                .keys()
                .map(move |k| format!("{g}.{k}"))
        })
        .collect();

    let groups: Vec<&String> = table.keys().collect();
    let used: BTreeSet<String> = source
        .split('"')
        .filter(|s| {
            s.split_once('.').is_some_and(|(g, k)| {
                groups.iter().any(|x| *x == g)
                    && !k.is_empty()
                    && k != "css"
                    && k.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            })
        })
        // The test in i18n.rs writes a date of its own.
        .map(str::to_owned)
        .collect();
    let missing: Vec<_> = used.difference(&known).collect();
    assert!(missing.is_empty(), "used but not written: {missing:?}");

    // These names are put together while the site runs.
    let built = |k: &str| k.starts_with("contact.") || k.starts_with("admin.group_");
    let unused: Vec<_> = known
        .difference(&used)
        .filter(|k| !built(k) && *k != "about.body")
        .collect();
    assert!(unused.is_empty(), "written but not used: {unused:?}");
}
