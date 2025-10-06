WITH processformByIdResultData AS (
SELECT DISTINCT
	procfrms.id AS id
    ,procfrms.form_position AS form_position
FROM process_forms procfrms
WHERE
	procfrms.process_id = @p1
	AND procfrms.form_id = @p2
	AND procfrms.form_position = @p3
    AND procfrms.active = 1
)
SELECT DISTINCT id, form_position FROM processformByIdResultData