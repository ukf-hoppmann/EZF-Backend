WITH processValueIdResultData AS (
SELECT DISTINCT
	processvalues.id AS id
	,processvalues.patient_id AS patientId
	,processvalues.process_id AS processId
	,processvalues.created_at AS createdAt
	,processvalues.current_step AS currentstep
FROM process_values processvalues
WHERE
	processvalues.id = @p1
	AND processvalues.created_by = @p2
    AND processvalues.active = 1
)
SELECT * FROM processValueIdResultData