WITH formValueResultData AS (
SELECT DISTINCT
	formvalues.id 
	,formvalues.process_id AS processId
	,formvalues.form_id AS formId
FROM form_values formvalues
WHERE
	formvalues.patient_id = @p1
	AND formvalues.created_by = @p2
	AND formvalues.active = 1
)
SELECT DISTINCT processId FROM formValueResultData