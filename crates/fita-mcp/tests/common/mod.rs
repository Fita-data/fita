//! A suppliers project with personal attributes, run once with the file
//! store, for the tool tests. Synthetic data only.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use fita_config::DecisionFiles;
use fita_core::{Decision, DecisionLog, RecordKey, RecordPair, Verdict};
use fita_mcp::{Options, Tools};
use fita_store::FileStore;
use tempfile::TempDir;

const FILES: [(&str, &str); 5] = [
    ("fita.yaml", "name: test\npacks: [es@0.1]\n"),
    (
        "domains/suppliers.yaml",
        "name: suppliers\nprefix: sup\nattributes:\n  - { name: tax_id, type: tax_id }\n  - { name: name, type: company_name }\n  - { name: email, type: email, personal: true }\n  - { name: phone, type: phone, personal: true }\n",
    ),
    (
        "sources/erp.yaml",
        "name: erp\ndomain: suppliers\nconnector: { type: csv, path: erp.csv }\nkey: id\nmapping: { tax_id: cif, name: nombre, email: correo, phone: telefono }\n",
    ),
    // 1 and 2 share a name and have valid, different tax ids: a conflict
    // for review. 3 and 4 share a name and join.
    (
        "erp.csv",
        "id,cif,nombre,correo,telefono\n\
1,B82135765,Suministros Inventados SL,ventas@suministros.example,600000001\n\
2,B00001008,Suministros Inventados SL,compras@suministros.example,\n\
3,,Transportes Ficticios SL,info@transportes.example,\n\
4,,Transportes Ficticios SL,,\n",
    ),
    (
        "rules/suppliers.yaml",
        "domain: suppliers\nrules:\n  - name: same_name\n    when: [equal(name)]\n    confidence: 0.9\n  - name: different_tax_id\n    when: [different(tax_id), valid(tax_id)]\n    action: never_merge\n",
    ),
];

/// The project, run once.
pub fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let packs = fita_config::bundled_packs();
    let pack_files = packs.iter().flat_map(|pack| {
        pack.files
            .iter()
            .map(|(path, content)| (path.as_str(), *content))
    });
    for (path, content) in pack_files.chain(FILES) {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    run(dir.path());
    dir
}

/// Runs the project again, as `fita run` would.
pub fn run(dir: &Path) {
    let project = fita_config::load(dir).unwrap();
    let mut store = FileStore::new(dir);
    fita_engine::run_with_store(&project, "suppliers", &mut store).unwrap();
}

/// Accepts the pair `erp/left` + `erp/right`.
pub fn accept(dir: &Path, left: &str, right: &str) {
    let decision = Decision {
        pair: RecordPair::new(RecordKey::new("erp", left), RecordKey::new("erp", right)).unwrap(),
        verdict: Verdict::Accept,
        rule: None,
        decided_at: None,
        note: None,
        decided_by: None,
    };
    DecisionFiles::new(dir)
        .append("suppliers", &decision)
        .unwrap();
}

/// The tools over the project in `dir`.
pub fn tools(dir: &Path, allow_personal: bool) -> Tools {
    Tools::new(&Options {
        project: dir.to_path_buf(),
        domains: Vec::new(),
        allow_personal,
    })
    .unwrap()
}
