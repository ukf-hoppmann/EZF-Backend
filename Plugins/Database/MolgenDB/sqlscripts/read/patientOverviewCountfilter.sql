WITH patientsOverviewCount AS (
    SELECT DISTINCT
    	id as patientId
    	,created_by
   	FROM patients
)
SELECT COUNT(DISTINCT patientsOverviewCount.patientId) AS tableCount
    FROM patientsOverviewCount 
    WHERE
		processPatientsCount.created_by IN ({})
   		{{valuefilter}}
