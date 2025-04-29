WITH formListResultData AS (
SELECT DISTINCT
	prc_forms.id AS id
	,prc_forms.form_id AS form_id
	,frms.form_name AS form_name
	,prc_forms.form_position AS form_position
FROM process_forms prc_forms
INNER JOIN processes procs ON
	procs.id = prc_forms.process_id
INNER JOIN forms frms ON
	frms.id = prc_forms.form_id
WHERE
	prc_forms.process_id = @p1
	AND prc_forms.created_by = @p2
	AND procs.active = 1
)
SELECT * FROM formListResultData
ORDER BY formListResultData.form_position ASC