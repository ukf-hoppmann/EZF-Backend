WITH processValueIdsByProcessIdResultData AS (
SELECT DISTINCT
	processvalues.id AS procvalueId
	,processvalues.patient_id 
	,processvalues.process_id
	,processvalues.created_by
	{{form_value_id_column}}
	,pat.id
	,pat.primary_hospital_id
	,pat.first_name
	,pat.last_name
	,pat.date_of_birth
	,pat.sex
	{{sorted_joined_value}}
FROM form_values formvalues
INNER JOIN process_values processvalues ON
    processvalues.id = formvalues.process_value_id
    AND processvalues.active = 1
    AND formvalues.active = 1
INNER JOIN forms frms ON
    frms.id = formvalues.form_id 
    AND frms.active = 1
    AND processvalues.active = 1
    AND formvalues.active = 1
INNER JOIN patients pat ON
    pat.id = processvalues.patient_id
	AND pat.created_by IN ({})
	{{filtered_table_conditions}}
{{sort_joining}}
WHERE
    processvalues.active = 1
    AND formvalues.active = 1
    AND frms.active = 1
)
