WITH patientListResultData AS (
SELECT DISTINCT
	p.id AS id
	,pat_id.patient_id AS identifier_id
	,pat_id.type AS identifier_type	
	,pat_id.value AS identifier_value
	,p.first_name
	,p.last_name
	,p.date_of_birth AS birth_date
	,p.sex
	,p.created_at AS created
FROM patients p
INNER JOIN patient_identifiers pat_id ON 
	pat_id.patient_id = p.id
WHERE
	pat_id.patient_id IS NOT NULL
)
SELECT * FROM patientListResultData
ORDER BY patientListResultData.created ASC