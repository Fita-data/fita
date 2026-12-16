# Rule functions

<!-- Written by hand. crates/fita-expr/tests/reference.rs fails when this table and the functions of fita-expr differ. -->

The conditions of a rule, in `when:`, are calls to these functions. Each one compares the two records of a pair on one attribute, or on a derived part such as `legal_name.core`. A list of conditions holds when all of them hold. Comparisons ignore upper and lower case unless the project or the attribute sets `case_sensitive: true`.

| Function | Holds when | Example |
|---|---|---|
| `equal` | both records have a value and the values are the same | `equal(tax_id)` |
| `different` | both records have a value and the values are not the same | `different(tax_id)` |
| `empty` | at least one of the two records has no value | `empty(email)` |
| `valid` | a pack checked both values and gave no warning | `valid(tax_id)` |
| `prefix` | both values start with the same `n` characters; a shorter value is used whole | `prefix(legal_name.core, 4)` |
| `suffix` | both values end with the same `n` characters; a shorter value is used whole | `suffix(phone, 6)` |
| `contains` | both values contain the text as whole words | `contains(legal_name, HOSPITAL)` |
| `in_list` | both values are in the list, kept as written | `in_list(postcode, 08001, 28001)` |
| `similarity` | the score that fits the type, from 0 to 1, passes the comparison | `similarity(legal_name.core) >= 0.85` |
| `jaro_winkler` | the Jaro-Winkler score of the spellings, from 0 to 1, passes the comparison | `jaro_winkler(city) >= 0.9` |
| `token_set` | the share of the words of the shorter value that the other has, from 0 to 1, passes the comparison | `token_set(legal_name.core) >= 0.6` |
| `levenshtein` | the number of single character edits between the values passes the comparison | `levenshtein(postcode) <= 1` |

Exactly one of `equal(x)`, `different(x)` and `empty(x)` holds for any pair.

## Keys

A merge or review rule needs at least one `equal`, `prefix` or `suffix` condition: its value is the key that finds the pairs to compare, so records that share no key are never compared by that rule. `equal(x)` implies `prefix(x, n)` and `suffix(x, n)`.

## Scores

`similarity`, `jaro_winkler`, `token_set` and `levenshtein` give a number and must be compared with one, using `>=`, `>`, `<=` or `<`. They are false when either value is missing.

- `similarity` uses the higher of Jaro-Winkler and token set for names and addresses, and Jaro-Winkler for text, codes and emails. Tax ids, phones, IBANs, BICs, amounts and dates have no similarity: compare them with `equal`.
- Scores go from 0 to 1, so `similarity(x) >= 85` is an error that suggests `0.85`.
- `levenshtein` is a distance: lower is closer, so compare it with `<=`.

## In never_merge rules

A `never_merge` rule needs a condition that two equal values fail, such as `different(tax_id)` or `similarity(legal_name.core) < 0.5`. Add `valid(x)` so a mistyped or placeholder value does not keep two records of the same company apart:

```yaml
- name: different_tax_id
  when: [different(tax_id), valid(tax_id)]
  action: never_merge
  on_conflict: keep_apart
```

## Not yet

`phonetic`, `distance_km` and `any: [...]` (one of several conditions) are planned. A rule that uses them is reported when the project loads.
