CREATE OR ALTER VIEW dbo.ProcessValueViewForEnums AS
	WITH enumValueIds AS (
	SELECT DISTINCT
		pv.id AS process_value_id
		,pf.form_position AS formPos
		,pf.form_id AS formId
		,frmfields.field_position AS fieldPos
		,frmfields.field_id AS fieldId
		,flds.field_label AS fieldLabel
		,eo.enum_option as enumValue
	FROM process_forms pf
	INNER JOIN process_values pv ON
		pv.process_id = pf.process_id
		AND pv.active = 1
		AND pf.active = 1
	INNER JOIN forms frms ON 
		frms.id = pf.form_id
		AND frms.active = 1
	INNER JOIN fields flds ON
		flds.active = 1
	INNER JOIN form_fields frmfields ON
		frmfields.form_id = pf.form_id
		AND flds.id = frmfields.field_id
		AND frmfields.active = 1

	OUTER APPLY (
		SELECT TOP (1) fv.*
		FROM form_values fv
		WHERE
            fv.process_value_id = pv.id
            AND fv.form_id = pf.form_id
            AND fv.patient_id = pv.patient_id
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
		ORDER BY fv.id  -- deterministisch; bei Bedarf ändern
	) AS fv

    -- CROSS APPLY (
    --     SELECT TOP (1) fv.*
    --     FROM form_values fv
    --     WHERE
    --         fv.process_value_id = pv.id
    --         AND fv.form_id = pf.form_id
    --         AND fv.patient_id = pv.patient_id
    --         AND fv.active = 1	        
    --         AND NOT EXISTS (
    --             SELECT 1
    --             FROM form_form_values ffv
    --             WHERE ffv.child_form_value_id = fv.id
    --         )
    --     ORDER BY fv.id
    -- ) AS fv

	INNER JOIN enum_options eo ON
		eo.field_id = frmfields.field_id
		AND eo.enum_option IS NOT NULL
		AND eo.active = 1
	INNER JOIN enum_values ev ON
		ev.form_value_id = fv.id
		AND ev.enum_id = eo.id
		AND ev.active = 1
	)
	SELECT DISTINCT * FROM enumValueIds;