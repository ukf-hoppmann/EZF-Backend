WITH patientResultData AS (
SELECT DISTINCT
	p.id AS id
	,p.primary_hospital_id AS hospital_id
FROM patients p
WHERE
	p.first_name = @p1
	AND p.last_name = @p2
	AND p.primary_hospital_id = @p3
	AND p.date_of_birth	= @p4
	AND p.sex = @p5
)
SELECT DISTINCT id, hospital_id FROM patientResultData