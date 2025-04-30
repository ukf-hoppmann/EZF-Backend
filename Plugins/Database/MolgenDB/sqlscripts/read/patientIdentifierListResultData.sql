WITH patientIdentifierListResultData AS (
SELECT DISTINCT
	patIdent.id
	,patIdent.type AS identifier_type	
	,patIdent.value AS identifier_value
FROM patient_identifiers patIdent
INNER JOIN patients pat ON 
	pat.id = patIdent.patient_id
WHERE
	patIdent.patient_id = @p1
    AND patIdent.created_by = @p2

)
SELECT * FROM patientIdentifierListResultData
