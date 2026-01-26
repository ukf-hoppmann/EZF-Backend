WITH processPatientsCount AS (
    SELECT DISTINCT
    	patientId
    	,primary_hospital_id
    	,first_name
    	,last_name
    	,date_of_birth
    	,sex
    	,created_by
    	,process_id
    	,process_value_id
   	FROM ProcessLabelView
)
SELECT COUNT(DISTINCT processPatientsCount.process_value_id) AS tableCount
    FROM processPatientsCount 
    INNER JOIN ProcessValueView pvv ON 
    	pvv.patientId = processPatientsCount.patientId
    	AND pvv.process_value_id = processPatientsCount.process_value_id
		{{valuefilter}}
   	WHERE
    	processPatientsCount.process_id IN ({}) 
		AND processPatientsCount.created_by IN ({})

