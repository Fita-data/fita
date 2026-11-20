# Rules tour

A short walk through what a user sees when writing match rules: the errors
and warnings of `fita validate`, and what `fita run` and `fita export` report.
It is meant for reviewing the user experience of the rule language. All data
is synthetic.

```sh
examples/rules-tour/tour.sh            # uses `fita` from PATH
examples/rules-tour/tour.sh path/to/fita
```

The script creates a project in `$TMPDIR/fita-rules-tour/suppliers-tour` with
the Spain pack, a `suppliers` domain and two sources (`data/erp.csv`,
`data/crm.csv`), then runs the rule files in `steps/` one after another. A
step can bring its own domain file in `steps/domains/`, with the step's name.

## The data

| Tax id | Records | What the Spain pack says |
| --- | --- | --- |
| `B82135765` | erp/1, crm/C1 (written `b-82135765`) | valid CIF |
| `B00001008` | erp/2, same name and email as erp/1 | valid CIF, another company |
| `B82135766` | erp/3, crm/C4 | wrong check digit |
| `12345678Z` | erp/4, erp/5, crm/C3, three unrelated clients | placeholder |
| `DE123456789` | erp/6 | unknown format (a German VAT number) |
| none | crm/C2, same email as erp/1 and erp/2 | |
| none | erp/7 "Talleres Ejemplares Hermanos, S.L." and crm/C5 "Talleres Ejemplares Hnos", both in Zaragoza | |
| none | erp/8 "Transportes Fictisios, S.A.", a typo of erp/3, in Sevilla | |

## The steps

1. **`steps/1-mistakes.yaml`**, typical mistakes. Look for: the line and
   column of each error, the "did you mean" suggestions (including `emial`),
   the rule that can never match, the hint on which attributes `valid()`
   works on, and the warning shown together with the errors.
2. **`steps/2-surprises.yaml`**, rules that load but do not do what they
   seem to. Look for: each warning, then their consequences in the export.
   The three placeholder clients become one golden record (`sup_00003`), and
   `crm/C1` stays apart from `erp/1` although both have the valid tax id
   `B82135765`, because `keep_valid_apart` has no `different()`.
3. **`steps/3-clean.yaml`**, the same intent written so that every check
   passes. Look for: no warnings, `different_tax_id` keeping the two valid
   companies that share an email apart, the run saying which records each
   rule skipped or could not protect because their tax id is not valid, and
   why, and the city chosen by `most_frequent`.
4. **`steps/4-prefix-mistakes.yaml`**, typical mistakes with `prefix()` and
   `suffix()`: a count of 0, the arguments swapped, the count missing, a
   prefix of an empty value, and a suffix that `equal()` already requires.
5. **`steps/5-prefix.yaml`**, `prefix(name, 18)` with `equal(city)` finds the
   Talleres company written two ways (`sup_00004`), which share no tax id and
   no email: the run counts that link under the rule, and the export names
   the rule. It groups the Suministros records too, whatever the case of
   their city, and `different_tax_id` still keeps the two companies with
   valid, different tax ids apart.
6. **`steps/6-case-sensitive.yaml`**, the rules of step 5 with the domain in
   `steps/domains/6-case-sensitive.yaml`, where `city` is compared with its
   case. Look for: `crm/C1` (`MADRID`) no longer falls in the group of the
   Madrid records, so `different_tax_id` keeps 2 links apart instead of 3
   (the record still joins by its tax id), and the warning that
   `case_sensitive` has no effect on `name`, a company name that is always
   upper cased.
7. **`steps/7-score-mistakes.yaml`**, typical mistakes with the functions that
   give a number: a percentage instead of a score, no comparison, similarity
   of a tax id, two ranges that never meet, a comparison that always holds, a
   distance compared like a score, and a merge rule with only a score, which
   is skipped with a key to add.
8. **`steps/8-scores.yaml`**, `similarity(name) >= 0.9` with `prefix(name, 4)`,
   `equal(city)` and `in_list(city, ...)`: the typo erp/8 joins its company
   (`sup_00003`) and the Talleres pair joins too, each link named in the
   export, while `different_tax_id` still keeps the two Suministros companies
   apart.
9. **`steps/9-quotes.yaml`**, `contains(name, 'HOSPITAL')` inside `[...]` is
   not valid YAML; the error says how to write it.

## Transcript

Output of `tour.sh` with the current code.

```text
================ 1-mistakes ================

$ fita validate --project suppliers-tour
error: the project has 4 error(s):
  rules/suppliers.yaml:6:12: rule "same_tax_id": "equals(tax_id)": unknown function "equals", did you mean "equal"?
  rules/suppliers.yaml:8:18: rule "same_email": "equal(emial)": attribute "emial" does not exist, did you mean "email"?
  rules/suppliers.yaml:10:27: rule "impossible": equal(tax_id) and empty(tax_id) can never hold together, so the rule would never match
  rules/suppliers.yaml:12:32: rule "valid_email": "valid(email)": no validator checks attribute "email", so valid(email) would never hold; valid() works on tax_id
and 1 warning(s):
  rules/suppliers.yaml:14:26: rule "same_email_twice": equal(email) is written twice

================ 2-surprises ================

$ fita validate --project suppliers-tour
Project suppliers-tour is valid: 1 domain(s), 2 source(s)
warning: rules/suppliers.yaml:8:5: rule "same_tax_id" (confidence 1) comes after rule "same_email" (confidence 0.8), so a pair both match gets the lower confidence; list merge rules from the most to the least confident
warning: rules/suppliers.yaml:9:12: rule "same_tax_id": equal(tax_id) also matches values that failed their validator, which unrelated records can share, such as placeholder ids; add valid(tax_id) to match only valid values
warning: rules/suppliers.yaml:14:25: rule "same_name_other_tax_id": this merge rule joins records whose tax_id values are valid and different, which is usually a never_merge rule; add action: never_merge if that is the intent
warning: rules/suppliers.yaml:16:5: rule "keep_valid_apart" is never_merge without a condition that equal values fail, such as different() or similarity() < 0.5, so it also keeps apart records that agree; add one on the attribute whose values must differ
warning: rules/suppliers.yaml:16:5: rule "keep_valid_apart": confidence is not used by never_merge rules

$ fita run suppliers --project suppliers-tour
warning: rules/suppliers.yaml:8:5: rule "same_tax_id" (confidence 1) comes after rule "same_email" (confidence 0.8), so a pair both match gets the lower confidence; list merge rules from the most to the least confident
warning: rules/suppliers.yaml:9:12: rule "same_tax_id": equal(tax_id) also matches values that failed their validator, which unrelated records can share, such as placeholder ids; add valid(tax_id) to match only valid values
warning: rules/suppliers.yaml:14:25: rule "same_name_other_tax_id": this merge rule joins records whose tax_id values are valid and different, which is usually a never_merge rule; add action: never_merge if that is the intent
warning: rules/suppliers.yaml:16:5: rule "keep_valid_apart" is never_merge without a condition that equal values fail, such as different() or similarity() < 0.5, so it also keeps apart records that agree; add one on the attribute whose values must differ
warning: rules/suppliers.yaml:16:5: rule "keep_valid_apart": confidence is not used by never_merge rules
Ran suppliers: 2 source(s), 13 record(s), 5 rule(s)
Found 4 link(s) and built 9 golden record(s), 3 of them from more than one record
Rule "same_email" made 2 link(s)
Rule "same_tax_id" made 2 link(s)
Rule "keep_valid_apart" kept 3 link(s) apart
Rule "keep_valid_apart" could not protect records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Rule "same_name_other_tax_id" skipped records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Values with warnings: invalid_check_digit 2, placeholder 3, unknown_format 1
Pack es checked: tax_id 9
Saved in suppliers-tour/.fita

$ fita export suppliers --project suppliers-tour --format csv
master_id,tax_id,name,city,email,members,links
sup_00001,B82135765,SUMINISTROS INVENTADOS,MADRID,pedidos@inventados.example,crm/C1,
sup_00002,B82135765,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,crm/C2 | erp/1,crm/C2 + erp/1 by same_email
sup_00003,12345678Z,CLIENTE GENERICO TRES,Sevilla,,crm/C3 | erp/4 | erp/5,crm/C3 + erp/4 by same_tax_id | crm/C3 + erp/5 by same_tax_id
sup_00004,B82135766,TRANSPORTES FICTICIOS,Sevilla,info@ficticios.example,crm/C4 | erp/3,crm/C4 + erp/3 by same_email
sup_00005,,TALLERES EJEMPLARES HNOS,Zaragoza,,crm/C5,
sup_00006,B00001008,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,erp/2,
sup_00007,DE123456789,MUSTERHANDEL GMBH,Berlin,kontakt@muster.example,erp/6,
sup_00008,,TALLERES EJEMPLARES HERMANOS SL,Zaragoza,,erp/7,
sup_00009,,TRANSPORTES FICTISIOS SA,Sevilla,,erp/8,

================ 3-clean ================

$ fita validate --project suppliers-tour
Project suppliers-tour is valid: 1 domain(s), 2 source(s)

$ fita run suppliers --project suppliers-tour
Ran suppliers: 2 source(s), 13 record(s), 3 rule(s)
Found 3 link(s) and built 10 golden record(s), 2 of them from more than one record
Rule "same_email" made 2 link(s)
Rule "same_tax_id" made 1 link(s)
Rule "different_tax_id" kept 2 link(s) apart
Rule "different_tax_id" could not protect records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Rule "same_tax_id" skipped records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Values with warnings: invalid_check_digit 2, placeholder 3, unknown_format 1
Pack es checked: tax_id 9
Saved in suppliers-tour/.fita

$ fita export suppliers --project suppliers-tour --format csv
master_id,tax_id,name,city,email,members,links
sup_00001,B82135765,SUMINISTROS INVENTADOS,Madrid,pedidos@inventados.example,crm/C1 | crm/C2 | erp/1,crm/C1 + erp/1 by same_tax_id | crm/C2 + erp/1 by same_email
sup_00002,12345678Z,CLIENTE GENERICO TRES,Sevilla,,crm/C3,
sup_00003,B82135766,TRANSPORTES FICTICIOS,Sevilla,info@ficticios.example,crm/C4 | erp/3,crm/C4 + erp/3 by same_email
sup_00004,,TALLERES EJEMPLARES HNOS,Zaragoza,,crm/C5,
sup_00005,B00001008,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,erp/2,
sup_00006,12345678Z,CLIENTE GENERICO UNO,Valencia,,erp/4,
sup_00007,12345678Z,CLIENTE GENERICO DOS,Bilbao,,erp/5,
sup_00008,DE123456789,MUSTERHANDEL GMBH,Berlin,kontakt@muster.example,erp/6,
sup_00009,,TALLERES EJEMPLARES HERMANOS SL,Zaragoza,,erp/7,
sup_00010,,TRANSPORTES FICTISIOS SA,Sevilla,,erp/8,

================ 4-prefix-mistakes ================

$ fita validate --project suppliers-tour
error: the project has 4 error(s):
  rules/suppliers.yaml:5:25: rule "same_start": "prefix(name, 0)": prefix needs a whole number of characters, 1 or more, not 0
  rules/suppliers.yaml:7:19: rule "swapped": "suffix(4, email)": suffix takes the attribute first, then the number of characters, as in suffix(name, 4)
  rules/suppliers.yaml:9:23: rule "no_count": "prefix(name)": prefix takes an attribute and a number of characters but got 1 argument(s)
  rules/suppliers.yaml:11:29: rule "start_of_nothing": prefix(name, 8) and empty(name) can never hold together, so the rule would never match
and 1 warning(s):
  rules/suppliers.yaml:13:26: rule "redundant": suffix(email, 10) adds nothing, equal(email) already requires it

================ 5-prefix ================

$ fita validate --project suppliers-tour
Project suppliers-tour is valid: 1 domain(s), 2 source(s)

$ fita run suppliers --project suppliers-tour
Ran suppliers: 2 source(s), 13 record(s), 4 rule(s)
Found 4 link(s) and built 9 golden record(s), 3 of them from more than one record
Rule "same_email" made 2 link(s)
Rule "same_name_start_and_city" made 1 link(s)
Rule "same_tax_id" made 1 link(s)
Rule "different_tax_id" kept 3 link(s) apart
Rule "different_tax_id" could not protect records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Rule "same_tax_id" skipped records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Values with warnings: invalid_check_digit 2, placeholder 3, unknown_format 1
Pack es checked: tax_id 9
Saved in suppliers-tour/.fita

$ fita export suppliers --project suppliers-tour --format csv
master_id,tax_id,name,city,email,members,links
sup_00001,B82135765,SUMINISTROS INVENTADOS,Madrid,pedidos@inventados.example,crm/C1 | crm/C2 | erp/1,crm/C1 + erp/1 by same_tax_id | crm/C2 + erp/1 by same_email
sup_00002,12345678Z,CLIENTE GENERICO TRES,Sevilla,,crm/C3,
sup_00003,B82135766,TRANSPORTES FICTICIOS,Sevilla,info@ficticios.example,crm/C4 | erp/3,crm/C4 + erp/3 by same_email
sup_00004,,TALLERES EJEMPLARES HNOS,Zaragoza,,crm/C5 | erp/7,crm/C5 + erp/7 by same_name_start_and_city
sup_00005,B00001008,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,erp/2,
sup_00006,12345678Z,CLIENTE GENERICO UNO,Valencia,,erp/4,
sup_00007,12345678Z,CLIENTE GENERICO DOS,Bilbao,,erp/5,
sup_00008,DE123456789,MUSTERHANDEL GMBH,Berlin,kontakt@muster.example,erp/6,
sup_00009,,TRANSPORTES FICTISIOS SA,Sevilla,,erp/8,

================ 6-case-sensitive ================

$ fita validate --project suppliers-tour
Project suppliers-tour is valid: 1 domain(s), 2 source(s)
warning: domains/suppliers.yaml: attribute "name": case_sensitive has no effect, company_name values are normalized to one case

$ fita run suppliers --project suppliers-tour
warning: domains/suppliers.yaml: attribute "name": case_sensitive has no effect, company_name values are normalized to one case
Ran suppliers: 2 source(s), 13 record(s), 4 rule(s)
Found 4 link(s) and built 9 golden record(s), 3 of them from more than one record
Rule "same_email" made 2 link(s)
Rule "same_name_start_and_city" made 1 link(s)
Rule "same_tax_id" made 1 link(s)
Rule "different_tax_id" kept 2 link(s) apart
Rule "different_tax_id" could not protect records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Rule "same_tax_id" skipped records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Values with warnings: invalid_check_digit 2, placeholder 3, unknown_format 1
Pack es checked: tax_id 9
Saved in suppliers-tour/.fita

$ fita export suppliers --project suppliers-tour --format csv
master_id,tax_id,name,city,email,members,links
sup_00001,B82135765,SUMINISTROS INVENTADOS,Madrid,pedidos@inventados.example,crm/C1 | crm/C2 | erp/1,crm/C1 + erp/1 by same_tax_id | crm/C2 + erp/1 by same_email
sup_00002,12345678Z,CLIENTE GENERICO TRES,Sevilla,,crm/C3,
sup_00003,B82135766,TRANSPORTES FICTICIOS,Sevilla,info@ficticios.example,crm/C4 | erp/3,crm/C4 + erp/3 by same_email
sup_00004,,TALLERES EJEMPLARES HNOS,Zaragoza,,crm/C5 | erp/7,crm/C5 + erp/7 by same_name_start_and_city
sup_00005,B00001008,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,erp/2,
sup_00006,12345678Z,CLIENTE GENERICO UNO,Valencia,,erp/4,
sup_00007,12345678Z,CLIENTE GENERICO DOS,Bilbao,,erp/5,
sup_00008,DE123456789,MUSTERHANDEL GMBH,Berlin,kontakt@muster.example,erp/6,
sup_00009,,TRANSPORTES FICTISIOS SA,Sevilla,,erp/8,

================ 7-score-mistakes ================

$ fita validate --project suppliers-tour
error: the project has 4 error(s):
  rules/suppliers.yaml:5:50: rule "percent": "similarity(name) >= 85": similarity(name) >= 85 can never hold: scores go from 0 to 1, write 0.85 for 85%
  rules/suppliers.yaml:7:45: rule "no_number": "similarity(name)": similarity gives a number to compare, as in similarity(name) >= 0.85
  rules/suppliers.yaml:9:37: rule "similar_tax_id": "similarity(tax_id) >= 0.9": similarity cannot compare tax_id: tax_id values are compared exactly, use equal(tax_id)
  rules/suppliers.yaml:11:59: rule "opposite": jaro_winkler(name) >= 0.9 and jaro_winkler(name) < 0.5 can never hold together, so the rule would never match
and 3 warning(s):
  rules/suppliers.yaml:13:27: rule "always": similarity(name) >= 0 holds for any two values, so it only requires both records to have one
  rules/suppliers.yaml:15:27: rule "distance_as_score": levenshtein(name) >= 0.9 compares a distance like a score: levenshtein counts single character edits, a whole number, and lower is closer, as in levenshtein(name) <= 2
  rules/suppliers.yaml:16:5: rule "only_a_score" is skipped: until blocking is supported, a merge rule needs an equal(), prefix() or suffix() condition to find the pairs to compare, such as prefix(name, 4)

================ 8-scores ================

$ fita validate --project suppliers-tour
Project suppliers-tour is valid: 1 domain(s), 2 source(s)

$ fita run suppliers --project suppliers-tour
Ran suppliers: 2 source(s), 13 record(s), 4 rule(s)
Found 5 link(s) and built 8 golden record(s), 3 of them from more than one record
Rule "same_email" made 2 link(s)
Rule "same_tax_id" made 1 link(s)
Rule "similar_name_same_city" made 2 link(s)
Rule "different_tax_id" kept 3 link(s) apart
Rule "different_tax_id" could not protect records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Rule "same_tax_id" skipped records whose tax_id is not valid: invalid_check_digit 2, placeholder 3, unknown_format 1
Values with warnings: invalid_check_digit 2, placeholder 3, unknown_format 1
Pack es checked: tax_id 9
Saved in suppliers-tour/.fita

$ fita export suppliers --project suppliers-tour --format csv
master_id,tax_id,name,city,email,members,links
sup_00001,B82135765,SUMINISTROS INVENTADOS,Madrid,pedidos@inventados.example,crm/C1 | crm/C2 | erp/1,crm/C1 + erp/1 by same_tax_id | crm/C2 + erp/1 by same_email
sup_00002,12345678Z,CLIENTE GENERICO TRES,Sevilla,,crm/C3,
sup_00003,B82135766,TRANSPORTES FICTICIOS,Sevilla,info@ficticios.example,crm/C4 | erp/3 | erp/8,crm/C4 + erp/3 by same_email | crm/C4 + erp/8 by similar_name_same_city
sup_00004,,TALLERES EJEMPLARES HNOS,Zaragoza,,crm/C5 | erp/7,crm/C5 + erp/7 by similar_name_same_city
sup_00005,B00001008,SUMINISTROS INVENTADOS SL,Madrid,compras@inventados.example,erp/2,
sup_00006,12345678Z,CLIENTE GENERICO UNO,Valencia,,erp/4,
sup_00007,12345678Z,CLIENTE GENERICO DOS,Bilbao,,erp/5,
sup_00008,DE123456789,MUSTERHANDEL GMBH,Berlin,kontakt@muster.example,erp/6,

================ 9-quotes ================

$ fita validate --project suppliers-tour
error: the project has 1 error(s):
  rules/suppliers.yaml:6:54: invalid YAML: invalid trailing content after single-quoted scalar; inside [...] a quote can only wrap a whole entry, so write a condition with quotes on its own "- " line, or leave the text unquoted, as in contains(name, HOSPITAL)
```

## Changes from the first review of this tour

- Messages about a condition start with the condition, so a "did you mean"
  hint ends the line: `rule "same_tax_id": "equals(tax_id)": unknown function
  "equals", did you mean "equal"?`.
- Swapped letters get a suggestion too (`emial`, did you mean `email`).
- Messages about a whole rule point at its first line (`16:5`), and every
  message is listed in file order.
- `fita run` prints the project warnings first, so the results stay at the
  bottom of the terminal.
- A `never_merge` rule "could not protect" the records whose value is not
  valid; a merge rule "skipped" them.
- The warning codes of the values are one line: `Values with warnings: ...`.
- `most_frequent` is a survivorship strategy now. Step 3 uses it for `city`,
  so `sup_00001` is in `Madrid`, as most of its sources say, not `MADRID`.

Accepted as it is: the German VAT number is reported as `unknown_format`.
Production projects will list the packs of every country they have data
from, so such values will be checked by their own pack.

## Changes from the review of prefix() and suffix()

- Rules compare values without regard to upper and lower case, so
  `equal(city)` sees `Madrid` and `MADRID` as the same city, and the warning
  that `text` keeps its case is gone. Stored values keep their case. In step
  5, `crm/C1` (`MADRID`) now joins the Suministros group, and
  `different_tax_id` keeps one more link apart.
- `fita run` says how many links each rule made (`Rule "same_name_start_and_city"
  made 1 link(s)`), and the CSV export has a `links` column with the rule that
  joined each pair (`crm/C5 + erp/7 by same_name_start_and_city`).
- Whether case matters is a choice: `case_sensitive: true` in `fita.yaml`
  for the whole project, or on one attribute in its domain (step 6). It only
  matters for `text`, `code` and `address`; on other types it gives a
  warning, as their values are normalized to one case.

## Notes on contains(), in_list() and the scores

- A quoted text inside `[...]` breaks YAML before Fita reads the rule; the
  error now says how to write it (step 9). Block lists (`- ...`) take quotes.
- YAML errors give their place like every other message (`path:line:column`),
  and an unreadable `fita.yaml` no longer adds a second error about packs.
- Still seen: a duplicate key error ends with advice meant for programmers
  (`set DuplicateKeyPolicy in Options if acceptable`), and a source file that
  cannot be read makes survivorship report its source as unknown too.
