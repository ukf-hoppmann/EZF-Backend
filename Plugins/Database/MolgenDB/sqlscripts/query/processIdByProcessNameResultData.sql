WITH processIdByProcessNameResultData AS (
SELECT DISTINCT
	procs.id AS id
FROM processes procs
WHERE
	procs.process_name = @p1
   	AND procs.created_by = @p2
    AND procs.active = 1
)
SELECT DISTINCT id FROM processIdByProcessNameResultData