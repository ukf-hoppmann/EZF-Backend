WITH formValueIdResultData AS (
    SELECT DISTINCT
		fv.id AS id,
		fv.created_at AS createdAt,
		fv.changed_at AS changedAt,
		fv.created_by AS createdBy
    FROM form_values fv
    WHERE 
      	fv.patient_id = @p1
      	AND fv.process_value_id = @p2
      	AND fv.form_id = @p3
		AND fv.active = 1
      	AND (
            -- 1) form_value kommt überhaupt nicht in form_form_values vor
            NOT EXISTS (
                SELECT 1
                FROM form_form_values ffv
                WHERE ffv.form_value_id = fv.id
                   OR ffv.child_form_value_id = fv.id
            )
            -- 2) form_value ist Root (Parent, aber kein Child)
            OR (
                EXISTS (
                    SELECT 1
                    FROM form_form_values ffv
                    WHERE ffv.form_value_id = fv.id
                )
                AND NOT EXISTS (
                    SELECT 1
                    FROM form_form_values ffv2
                    WHERE ffv2.child_form_value_id = fv.id
                )
            )
      )
)
SELECT TOP (1) *
FROM formValueIdResultData
ORDER BY id;  -- deterministisch; nach Bedarf anpassen, z.B. ORDER BY created_at DESC


-- WITH formValueIdResultData AS (∂
-- SELECT DISTINCT
-- 	formvalues.id AS id
-- 	,formvalues.created_at AS createdAt
-- 	,formvalues.changed_at AS changedAt
-- 	,formvalues.created_by AS createdBy
-- FROM form_values formvalues
-- WHERE
-- 	formvalues.patient_id = @p1
-- 	AND formvalues.process_value_id = @p2
-- 	AND formvalues.form_id = @p3
--     AND formvalues.active = 1
-- )
-- SELECT DISTINCT * FROM formValueIdResultData