WITH patientIdentifierListResultData AS (
SELECT DISTINCT
	patIdent.id
	,patIdent.type AS identifier_type	
	,patIdent.value AS identifier_value
FROM patient_identifiers patIdent
WHERE
	patIdent.patient_id IN ({})
)
SELECT * FROM patientIdentifierListResultData
