WITH initProcessCreatedAtData AS (
    SELECT
        MIN(processes.created_at) AS initialCreatedAt
    FROM processes processes
),

processValueIdByPatientIdResultData AS (
SELECT DISTINCT
	processvalues.id AS id
	,processvalues.patient_id AS patientId
	,processvalues.process_id AS processId
	,processvalues.current_step AS currentStep
	,processvalues.active AS active
	,processvalues.created_at AS createdAt
FROM process_values processvalues
WHERE
	processvalues.patient_id = @p1
	AND processvalues.active = 1
)

SELECT DISTINCT processValueIdByPatientIdResultData.*, initProcessCreatedAtData.initialCreatedAt 
FROM processValueIdByPatientIdResultData
CROSS JOIN initProcessCreatedAtData;