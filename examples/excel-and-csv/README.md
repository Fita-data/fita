# Excel and CSV

Two exports of the same invented customers, as they usually arrive:

- `clientes.xlsx`, from an ERP: a sheet called `Clientes`, column names in Spanish, postcodes stored as numbers (so `08014` lost its zero), company names in capitals with `S.L.` and `S.A.`, one customer typed twice, one placeholder tax id (`B00000000`) and one empty.
- `crm_export.csv`, from a CRM: Latin-1, semicolons and Windows line ends, other spellings of the same companies (`Ferretería Almenara` and `FERRETERIA ALMENARA S.L.`), tax ids with `ES` in front or missing, one with a wrong check digit, a company with a name close to another one that is not the same (`Talleres Brezo` and `Talleres Brezal`), and a driving school with no tax id at another address than in the ERP, which may be a second branch or a move.

From this folder:

```sh
fita init customers --pack es --from clientes.xlsx
cd customers
fita sources add ../crm_export.csv
fita sources test crm_export
fita run customers
fita review list customers
fita explain customers --left clientes/C0001 --right crm_export/CRM-109
fita export customers --format xlsx --out golden.xlsx
```

- `fita init --from` reads the sheet, suggests which column is which attribute and writes starter rules. Without a terminal it takes the suggestion; in one, it asks first.
- `fita sources add` detects the encoding and the separator of the CSV and suggests its mapping to the same attributes.
- `fita sources test` shows what normalization makes of the first rows: `ESB46100525` becomes `B46100525`, while the postcode `8014` stays as it is. To get its zero back, add `pad: 5` to the postcode line of `domains/customers.yaml`, `{ name: postcode, type: code, pad: 5 }`, and test again.
- `fita run` finds 17 customers in 26 records and reports the placeholder and the wrong check digit.
- `fita review list` shows the one pair the rules leave to a person: the two `Autoescuela Semáforo` records share a postcode and a name, but no tax id, phone or email. Decide with `fita review accept` or `fita review reject`, or open `fita review customers` in a terminal.
- `fita explain --left --right` says why `Talleres Brezal` and `Talleres Brezo` were kept apart.
- `golden.xlsx` has a sheet of golden records, one of members, one of pairs to review and one about the run.
