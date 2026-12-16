-- One row per customer, with how many source records stand behind it.
select
    master_id,
    tax_id,
    legal_name,
    legal_name_core,
    email,
    phone,
    city,
    member_count,
    member_count > 1 as found_in_several_records
from {{ source('fita', 'customers_master') }}
