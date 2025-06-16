WITH processValueIdByPatientAndProcessIdResultData AS (
SELECT DISTINCT
	processvalues.id AS id
	,processvalues.patient_id AS patientId
	,processvalues.process_id AS processId
	,processvalues.current_step AS currentStep
	,processvalues.created_at AS createdAt
FROM process_values processvalues
WHERE
	processvalues.patient_id = @p1
	AND processvalues.process_id = @p2
	AND processvalues.active = 1
)
SELECT DISTINCT id, patientId, processId, currentStep, createdAt FROM processValueIdByPatientAndProcessIdResultData