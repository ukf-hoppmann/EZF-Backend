WITH patientIdentifierResultData AS (
SELECT DISTINCT
	patIdent.patient_id AS patientId
FROM patient_identifiers patIdent
WHERE
    patIdent.[type] = @p1
    AND patIdent.value = @p2
)
SELECT DISTINCT patientId FROM patientIdentifierResultData