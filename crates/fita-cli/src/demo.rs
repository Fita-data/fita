//! Files of `examples/demo`, embedded so `fita init --demo` works from any
//! folder.

/// Every file of the demo project, as (relative path, content).
pub const FILES: &[(&str, &str)] = &[
    (
        "fita.yaml",
        include_str!("../../../examples/demo/fita.yaml"),
    ),
    (
        "domains/customers.yaml",
        include_str!("../../../examples/demo/domains/customers.yaml"),
    ),
    (
        "sources/billing.yaml",
        include_str!("../../../examples/demo/sources/billing.yaml"),
    ),
    (
        "sources/crm.yaml",
        include_str!("../../../examples/demo/sources/crm.yaml"),
    ),
    (
        "rules/customers.yaml",
        include_str!("../../../examples/demo/rules/customers.yaml"),
    ),
    (
        "data/billing.csv",
        include_str!("../../../examples/demo/data/billing.csv"),
    ),
    (
        "data/crm.csv",
        include_str!("../../../examples/demo/data/crm.csv"),
    ),
];
