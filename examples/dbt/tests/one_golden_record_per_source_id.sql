-- A source record belongs to one golden record at a time.
select source, source_id
from {{ ref('customer_source_ids') }}
group by source, source_id
having count(*) > 1
