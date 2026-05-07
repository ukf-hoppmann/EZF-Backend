WITH initProcessCreatedAtData AS (
    SELECT
        MIN(processes.created_at) AS initialCreatedAt
    FROM processes processes
),

processValueIdResultData AS (
SELECT DISTINCT
	processvalues.id AS id
	,processvalues.patient_id AS patientId
	,processvalues.process_id AS processId
	,processvalues.current_step AS currentStep
	,processvalues.active AS active
	,processvalues.created_at AS createdAt
FROM process_values processvalues
INNER JOIN processes procs ON
	procs.id = processvalues.process_id
WHERE
	processvalues.id = @p1
    AND processvalues.active = 1
)

SELECT processValueIdResultData.*, initProcessCreatedAtData.initialCreatedAt
FROM processValueIdResultData
CROSS JOIN initProcessCreatedAtData;