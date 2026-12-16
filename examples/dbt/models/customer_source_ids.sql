-- Every source id with the golden record it belongs to today. A retired
-- golden record id is replaced by the one in use, so old references still
-- find their customer.
select
    crossref.source,
    crossref.source_id,
    coalesce(redirect.new_master_id, crossref.master_id) as master_id
from {{ source('fita', 'customers_crossref') }} as crossref
left join {{ source('fita', 'master_redirect') }} as redirect
    on redirect.old_master_id = crossref.master_id
where crossref.valid_to is null
