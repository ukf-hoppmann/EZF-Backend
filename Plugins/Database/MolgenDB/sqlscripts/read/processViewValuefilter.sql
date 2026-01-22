-- for data only specific process ids and created_by ids with filtering on field values
{{sort_declarations}}

DECLARE @processValueIds TABLE (processValueId uniqueidentifier);
BEGIN
    WITH procValueids AS (
    SELECT DISTINCT process_value_id AS processValueId
            FROM ProcessValueView
            WHERE 
				process_id IN ({})
				AND created_by IN ({})
    )
    INSERT INTO @processValueIds (processValueId) 
    	SELECT * FROM procValueids
    	ORDER BY processValueId
		{{row_limitation}}
END;

WITH processPatients AS (
    SELECT DISTINCT
    	patientId
    	,piz as primary_hospital_id
    	,firstname as first_name
    	,lastname as last_name
    	,date_of_birth
    	,sex
    	,created_by
    	,process_id
    	,process_value_id
   	FROM ProcessPatientView
)
SELECT DISTINCT
		processPatients.*
    	,pvv.formId
		,pvv.formPos
    	,pvv.fieldLabel
    	,pvv.fieldId
    	,pvv.fieldPos
    	,pvv.formLabel
    	,pvv.fieldName
    	,pvv.fieldAbbreviation
    	,pvv.fieldType
    	,pvv.fieldMandatory
    	,pvv.fieldActive
    	,pvv.textValue
    	,pvv.datetimeValue
    	,pvv.boolValue
    	,pvv.numberValue
    	,pvv.enumValue
		{{select_sorting_value}}
    FROM processPatients 
    INNER JOIN ProcessValueView pvv ON 
    	pvv.patientId = processPatients.patientId
    	AND pvv.process_value_id = processPatients.process_value_id 
		AND pvv.process_value_id IN (SELECT processValueId FROM @processValueIds)
		{{valuefilter}}
	{{sort_joining}}
    WHERE
    	processPatients.process_id IN ({}) 
		AND processPatients.created_by IN ({})
		{{ordering}}
