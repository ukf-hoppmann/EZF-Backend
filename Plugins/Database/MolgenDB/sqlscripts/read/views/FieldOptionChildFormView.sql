CREATE OR ALTER VIEW dbo.FieldOptionChildFormView AS
	WITH fieldOptionValues AS (
		SELECT
			flds.id AS fieldId,
			frms.id AS formId,
			frms.form_name AS formName,
			ffv.form_value_id AS formValueId,
			ffv.child_form_value_id AS childFormValueId,
			ffv.active AS active
		FROM form_form_values ffv
		INNER JOIN form_values fv ON
			fv.id = ffv.child_form_value_id
			AND fv.active = 1
			AND ffv.active = 1
		INNER JOIN process_values pv ON
			pv.id = fv.process_value_id
			AND pv.active = 1
		INNER JOIN patients pat ON
			pat.id = fv.patient_id
		INNER JOIN forms frms ON 
			frms.id = fv.form_id
            AND frms.active = 1
		INNER JOIN fields flds ON 
			flds.id = ffv.field_id
            AND flds.active = 1
	)
	SELECT DISTINCT * FROM fieldOptionValues;

{
	"is_new": false,
	"patient_id": "945d5e83-68af-44fa-b16f-b4500bb39fdd",
	"process_form": {
		"active": true,
		"form_fields": [
			{
				"active": true,
				"field_id": "bee1ed48-9777-439e-aab5-c700ca7d63ac",
				"field_label": "Test form field",
				"field_mandatory": false,
				"field_name": "Test form field",
				"field_options": [
					{
						"active": true,
						"id": "f21d4c0f-7717-452d-9ce1-dec1b696e973",
						"option": "3c158983-cb8b-4dcb-9003-46207e01e932"
					}
				],
				"field_order": 0,
				"field_type": "form",
				"field_value": null
			},
			{
				"active": true,
				"field_id": "c7057b98-637d-4032-9c8b-71a0a4153507",
				"field_label": "Test value",
				"field_mandatory": false,
				"field_name": "Test value",
				"field_order": 1,
				"field_type": "bool",
				"field_value": true
			}
		],
		"form_id": "3c158983-cb8b-4dcb-9003-46207e01e932",
		"form_label": "Testform (recursive)",
		"form_name": "Testform (recursive)",
		"form_position": 5,
		"parent_form_value_id": "eeb66411-1189-41a1-9981-7dd945eacf81",
		"child_form_value_id": "f21d4c0f-7717-452d-9ce1-dec1b696e973"
	},
	"process_id": "cb18ec4a-f364-4f79-9b78-256bd3d71d77",
	"process_value_id": "a953f884-39ed-4fca-9f25-02def28f2ed0"
}