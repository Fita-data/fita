# fita-connect

Source connectors for Fita. Reads delimited text files (CSV, TSV, gzipped or not) and spreadsheets (`.xlsx`, `.xlsm`, `.xls`, `.ods`) row by row, detecting encoding, separator and header row, and hands the rows to the engine as records.

Part of [Fita](https://github.com/Fita-data/fita), explainable entity resolution and golden records for messy customer and supplier data. This crate is an internal building block of the `fita` command line tool and covers the readers Fita supports. Its API may change between minor versions until 1.0. To use Fita, install the `fita` binary: see the [documentation](https://fita-data.github.io/fita-docs/).

License: Apache-2.0.
