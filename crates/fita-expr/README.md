# fita-expr

The rule expression language of Fita: parser and evaluator for conditions such as `equal(tax_id)` or `similarity(legal_name) >= 0.9`.

Part of [Fita](https://github.com/Fita-data/fita), explainable entity resolution and golden records for messy customer and supplier data. This crate is an internal building block of the `fita` command line tool and covers every rule function and the checks that run before a rule is used. Its API may change between minor versions until 1.0. To use Fita, install the `fita` binary: see the [documentation](https://fita-data.github.io/fita-docs/).

License: Apache-2.0.
