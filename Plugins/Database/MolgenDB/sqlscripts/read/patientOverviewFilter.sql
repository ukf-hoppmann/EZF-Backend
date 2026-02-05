WITH patientsOverview AS (
    SELECT DISTINCT
    	primary_hospital_id
    	,first_name
    	,last_name
    	,date_of_birth
    	,sex
    	,created_by
   	FROM patients
)
SELECT DISTINCT * FROM patientsOverview 
    WHERE
		patientsOverview.created_by IN ({})
		{{valuefilter}}
		{{ordering}}
   		{{row_limitation}}

