# Warnings

<!-- Generated from WarningCode in fita-core. Do not edit by hand. -->

A run counts each warning by its code in its summary, with up to three examples: the record, the attribute and the value, masked when the attribute is `personal`. A code never changes once released.

## Normalization

| Code | Meaning |
|---|---|
| `W_INVALID_CHECK_DIGIT` | The check digit or letter does not match the rest of the value: it was mistyped or made up. |
| `W_MISSING_CHECK_DIGIT` | The value looks right but has no check digit or letter at all. |
| `W_UNKNOWN_FORMAT` | The value has none of the formats the pack knows for its type. |
| `W_INVALID_LENGTH` | The value has a known format but too many or too few digits. |
| `W_PLACEHOLDER` | The value is a filler such as all zeros or 12345678, not a real one. It can pass the check digit, so it is never valid for matching. |
| `W_UNEXPECTED_KIND` | The value is of a kind the attribute does not take, such as a person's tax id where only companies are expected. |
| `W_FOREIGN_COUNTRY` | The value belongs to another country than the pack's, such as a phone with a foreign country code, or a record whose country has no pack in the project. |
| `W_UNKNOWN_COUNTRY` | The country attribute of the record holds a value Fita cannot read as a country, so the record uses the packs of its source or project. |
| `W_UNKNOWN_BANK` | The value names a bank, by its code or its BIC, that the pack does not know in its country. |
| `W_INVALID_DATE` | The value is written like a date, but that day does not exist, such as the 31st of February. |
| `W_FOREIGN_CURRENCY` | The amount is in another currency than the pack's home currency. |
| `W_UNKNOWN_CURRENCY` | The amount names a currency the pack does not know. |
| `W_INVALID_DECIMALS` | The amount has decimals its currency does not have, such as a fraction of a euro cent. |
| `W_NOT_CHECKED` | A rule with valid(x) skipped the value because no pack checked it: the attribute's type has no validator in the project's packs. |

## Matching

| Code | Meaning |
|---|---|
| `W_BLOCK_TOO_LARGE` | A group of records sharing the key of a rule was larger than max_block_size, so its records were not compared pair by pair. It usually comes from a value many records share, such as a placeholder; add valid(x) to the rule or raise max_block_size in fita.yaml. |
