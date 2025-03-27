WITH singlePatientResult AS (
SELECT DISTINCT
	p.id AS id
	,pat_id.patient_id AS patient_id
FROM patients p
INNER JOIN patient_identifiers pat_id ON 
	pat_id.patient_id = p.id
WHERE
	pat_id.patient_id = @p2
	OR (
		pat_id.[type] = @p1  -- should be a 'piz'
		AND pat_id.value = @p2
	)
)
SELECT * FROM singlePatientResult