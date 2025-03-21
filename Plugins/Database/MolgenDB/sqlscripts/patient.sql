WITH singlePatientResult AS (
SELECT DISTINCT
	p.id AS id
	,pat_id.patient_id AS patient_id
FROM patients p
INNER JOIN patient_identifiers pat_id ON 
	pat_id.patient_id = p.id
WHERE
	pat_id.[type] = 'piz'
	AND pat_id.value = @P1
)
SELECT * FROM singlePatientResult