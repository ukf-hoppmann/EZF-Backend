WITH processValueIdsByProcessIdResultData AS (
SELECT DISTINCT
	processvalues.id AS procvalueId
	,processvalues.patient_id 
	,processvalues.process_id
	,processvalues.created_by
	,pat.id
	,pat.primary_hospital_id
	,pat.first_name
	,pat.last_name
	,pat.date_of_birth
	,pat.sex
	{{sorted_joined_value}}
FROM process_values processvalues
INNER JOIN patients pat ON 
	pat.id = processvalues.patient_id
	AND pat.created_by IN ({})
	{{filtered_table_conditions}}
{{sort_joining}}
WHERE
	processvalues.active = 1
)
