WITH patientResultData AS (
SELECT DISTINCT
	p.id AS id
	,p.primary_hospital_id AS hospital_id
FROM patients p
WHERE
	p.primary_hospital_id = @p1
)
SELECT DISTINCT id, hospital_id FROM patientResultData