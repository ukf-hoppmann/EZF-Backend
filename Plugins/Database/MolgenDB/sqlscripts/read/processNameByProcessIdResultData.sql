WITH processNameByProcessIdResultData AS (
SELECT DISTINCT
	procs.process_name
FROM processes procs
WHERE
	procs.id = @p1
    AND procs.active = 1
)
SELECT DISTINCT process_name FROM processNameByProcessIdResultData