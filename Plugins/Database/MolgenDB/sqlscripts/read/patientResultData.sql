WITH patientResultData AS (
SELECT DISTINCT
	p.id AS id
FROM patients p
WHERE
	p.first_name = @p1
	AND p.last_name = @p2
	AND p.date_of_birth	= @p3
	AND p.sex = @p4
)
SELECT DISTINCT id FROM patientResultData