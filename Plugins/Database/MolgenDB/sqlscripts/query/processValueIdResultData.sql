WITH processValueIdResultData AS (
SELECT DISTINCT
	processvalues.id AS id
	,processvalues.current_step AS currentstep
FROM process_values processvalues
WHERE
	processvalues.patient_id = @p1
	AND processvalues.process_id = @p2
	AND processvalues.created_by = @p3
    AND processvalues.active = 1
)
SELECT * FROM processValueIdResultData