//! Files of the demo project, embedded so `fita init --demo` works from any
//! folder. They live in `crates/fita/demo/` so they travel in the published
//! crate; `examples/demo` is the same project for people browsing the
//! repository, and a test fails if the two differ.

/// Every file of the demo project, as (relative path, content).
pub const FILES: &[(&str, &str)] = &[
    ("fita.yaml", include_str!("../demo/fita.yaml")),
    (
        "domains/customers.yaml",
        include_str!("../demo/domains/customers.yaml"),
    ),
    (
        "sources/billing.yaml",
        include_str!("../demo/sources/billing.yaml"),
    ),
    ("sources/crm.yaml", include_str!("../demo/sources/crm.yaml")),
    (
        "rules/customers.yaml",
        include_str!("../demo/rules/customers.yaml"),
    ),
    ("data/billing.csv", include_str!("../demo/data/billing.csv")),
    ("data/crm.csv", include_str!("../demo/data/crm.csv")),
    ("README.md", include_str!("../demo/README.md")),
];
