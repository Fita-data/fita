# fita demo

A small project made by `fita init demo --demo`: 55 customer records from a billing system (`data/billing.csv`) and a CRM (`data/crm.csv`), all invented, with the usual mess. Tax ids written as `B-00001743`, `es A.00.007.294` or in lower case, phones in five formats, emails in capitals, and the same company in both sources.

Run these from the folder `fita init demo --demo` made. (In the fita repository, `examples/demo` is the same project without the `packs/` folder that `init` adds, so make a copy with `fita init` to run it.)

```sh
fita run customers
fita explain customers cus_00001
fita diagnose customers --out report.html
fita export customers --format csv --out golden.csv
```

- `fita run` reads both sources, normalizes them with the Spain pack, links records with the rules of `rules/customers.yaml` and builds 40 golden records.
- `fita explain` shows where each value of `cus_00001` comes from and which conditions of which rule joined its two records.
- `fita diagnose` writes a one-file HTML report of what it found. Open `report.html` in a browser.
- `fita export` writes one row per golden record.

## What is in the folder

| File | What it says |
| --- | --- |
| `fita.yaml` | the project: its name and the Spain pack |
| `domains/customers.yaml` | the attributes of a customer and their types |
| `sources/billing.yaml`, `sources/crm.yaml` | where each source is and which column is which attribute |
| `rules/customers.yaml` | when two records are the same customer, and which value wins |
| `packs/es/` | the Spain pack, copied so the project keeps the version it was tested with |

Try changing a rule, such as removing `same_email`, and run again: `fita run` says which golden records were joined or split. To start from your own files instead, see `fita init --help`.
