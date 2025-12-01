DECLARE @sql NVARCHAR(MAX) = 'DECLARE @gatherdProcessValueIds TABLE (patId uniqueidentifier, id uniqueidentifier);
DECLARE @formValueIds TABLE (label varchar(255), patId uniqueidentifier, formpos int, formId uniqueidentifier, processvalueId uniqueidentifier, id uniqueidentifier);
DECLARE @textValueIds TABLE (label varchar(255), value varchar(255), formvalueId uniqueidentifier, patId uniqueidentifier, formId uniqueidentifier, fieldId uniqueidentifier, id uniqueidentifier);
DECLARE @boolValueIds TABLE (label varchar(255), value bit, formvalueId uniqueidentifier, patId uniqueidentifier, formId uniqueidentifier, fieldId uniqueidentifier, id uniqueidentifier);
DECLARE @dateValueIds TABLE (label varchar(255), value datetime, formvalueId uniqueidentifier, patId uniqueidentifier, formId uniqueidentifier, fieldId uniqueidentifier, id uniqueidentifier);
DECLARE @numberValueIds TABLE (label varchar(255), value float, formvalueId uniqueidentifier, patId uniqueidentifier, formId uniqueidentifier, fieldId uniqueidentifier, id uniqueidentifier);
DECLARE @enumValueIds TABLE (label varchar(255), value varchar(255), formvalueId uniqueidentifier, patId uniqueidentifier, formId uniqueidentifier, fieldId uniqueidentifier, id uniqueidentifier);
DECLARE @processId uniqueidentifier = {PROCID};

BEGIN
	WITH processValueIds AS (
	SELECT
		processvalues.id AS procvalueId
		,processvalues.patient_id 
		,processvalues.process_id
	FROM process_values processvalues
	INNER JOIN patients pat ON 
		pat.id = processvalues.patient_id
	WHERE
		processvalues.active = 1
	)
    INSERT INTO @gatherdProcessValueIds (patId, id) 
        SELECT DISTINCT processValueIds.patient_id, processValueIds.procvalueId FROM processValueIds 
        WHERE 
			processValueIds.process_id = @processId

END;

BEGIN
	
	WITH formValueIds AS (
	SELECT DISTINCT
		formvalues.id AS formvalueId
		,formvalues.process_value_id AS processValueId
		,frms.form_label AS label
		,processforms.form_position AS formposition
		,formvalues.patient_id 
		,formvalues.form_id
	FROM form_values formvalues
	INNER JOIN @gatherdProcessValueIds procvalueids ON 
		procvalueids.id = formvalues.process_value_id
	INNER JOIN forms frms ON 
		frms.id = formvalues.form_id
	INNER JOIN process_forms processforms ON 
		processforms.form_id = frms.id
	WHERE
		formvalues.active = 1
	)
	INSERT INTO @formValueIds (label, patId, formpos, formId, processvalueId, id) 
        SELECT DISTINCT formValueIds.label, formValueIds.patient_id, formValueIds.formposition, formValueIds.form_id, formValueIds.processvalueId, formValueIds.formvalueId FROM formValueIds

END;

BEGIN
	
	WITH textvalueIds AS (
	SELECT DISTINCT
		textvalues.id AS textvalueId
		,textvalues.field_id
		,textvalues.value
		,datafields.field_label AS field_label
		,formvalueids.id AS formvalueId		
		,formvalueids.patId AS patId
		,formvalueids.formId AS formId
	FROM text_values textvalues
	INNER JOIN @formValueIds formvalueids ON 
		formvalueids.id = textvalues.form_value_id
	INNER JOIN fields datafields ON 
		datafields.id = textvalues.field_id
	WHERE
		textvalues.active = 1
	)
	INSERT INTO @textValueIds (label, value, formvalueId, patId, formId, fieldId, id) 
        SELECT DISTINCT textvalueIds.field_label, textvalueIds.value, textvalueIds.formvalueId, textvalueIds.patId, textvalueIds.formId, textvalueIds.field_id, textvalueIds.textvalueId FROM textvalueIds

END;

BEGIN
	
	WITH boolvalueIds AS (
	SELECT DISTINCT
		boolvalues.id AS textvalueId
		,boolvalues.field_id
		,boolvalues.value
		,datafields.field_label AS field_label
		,formvalueids.id AS formvalueId		
		,formvalueids.patId AS patId
		,formvalueids.formId AS formId
	FROM boolean_values boolvalues
	INNER JOIN @formValueIds formvalueids ON 
		formvalueids.id = boolvalues.form_value_id
	INNER JOIN fields datafields ON 
		datafields.id = boolvalues.field_id
	WHERE
		boolvalues.active = 1
	)
	INSERT INTO @boolValueIds (label, value, formvalueId, patId, formId, fieldId, id) 
        SELECT DISTINCT boolvalueIds.field_label, boolvalueIds.value, boolvalueIds.formvalueId, boolvalueIds.patId, boolvalueIds.formId, boolvalueIds.field_id, boolvalueIds.textvalueId FROM boolvalueIds

END;

BEGIN
	
	WITH datevalueIds AS (
	SELECT DISTINCT
		datevalues.id AS datevalueId
		,datevalues.field_id
		,datevalues.start AS value
		,datafields.field_label AS field_label
		,formvalueids.id AS formvalueId
		,formvalueids.patId AS patId
		,formvalueids.formId AS formId
	FROM datetime_values datevalues
	INNER JOIN @formValueIds formvalueids ON 
		formvalueids.id = datevalues.form_value_id
	INNER JOIN fields datafields ON 
		datafields.id = datevalues.field_id
	WHERE
		datevalues.active = 1
	)
	INSERT INTO @dateValueIds (label, value, formvalueId, patId, formId, fieldId, id) 
        SELECT DISTINCT datevalueIds.field_label, datevalueIds.value, datevalueIds.formvalueId, datevalueIds.patId, datevalueIds.formId, datevalueIds.field_id, datevalueIds.datevalueId FROM datevalueIds

END;

BEGIN
	
	WITH numbervalueIds AS (
	SELECT DISTINCT
		numbervalues.id AS numbervalueId
		,numbervalues.field_id
		,numbervalues.value
		,datafields.field_label AS field_label
		,formvalueids.id AS formvalueId
		,formvalueids.patId AS patId
		,formvalueids.formId AS formId
	FROM number_values numbervalues
	INNER JOIN @formValueIds formvalueids ON 
		formvalueids.id = numbervalues.form_value_id
	INNER JOIN fields datafields ON 
		datafields.id = numbervalues.field_id
	WHERE
		numbervalues.active = 1
	)
	INSERT INTO @numberValueIds (label, value, formvalueId, patId, formId, fieldId, id) 
        SELECT DISTINCT numbervalueIds.field_label, numbervalueIds.value, numbervalueIds.formvalueId, numbervalueIds.patId, numbervalueIds.formId, numbervalueIds.field_id, numbervalueIds.numbervalueId FROM numbervalueIds

END;

BEGIN
	
	WITH eumvalueIds AS (
	SELECT DISTINCT
		enumvalues.id AS enumvalueId
		,enumoptions.field_id AS field_id
		,enumoptions.enum_option AS value
		,datafields.field_label AS field_label
		,formvalueids.id AS formvalueId
		,formvalueids.patId AS patId
		,formvalueids.formId AS formId
	FROM enum_values enumvalues
	INNER JOIN @formValueIds formvalueids ON 
		formvalueids.id = enumvalues.form_value_id
	INNER JOIN enum_options enumoptions ON 
		enumoptions.id = enumvalues.enum_id
	INNER JOIN fields datafields ON 
		datafields.id = enumoptions.field_id
	WHERE
		enumvalues.active = 1
	)
	INSERT INTO @enumValueIds (label, value, formvalueId, patId, formId, fieldId, id) 
        SELECT DISTINCT eumvalueIds.field_label, eumvalueIds.value, eumvalueIds.formvalueId, eumvalueIds.patId, eumvalueIds.formId, eumvalueIds.field_id, eumvalueIds.enumvalueId FROM eumvalueIds

END;

WITH processViewTableResultData AS (
SELECT DISTINCT
	formvalues.processValueId AS processValueId
	,formvalues.patId AS patientId
	,formvalues.formpos AS formposition
	,formvalues.formId AS formId
	,formvalues.label AS form_label
	,textvalues.id AS text_value_id
	,textvalues.fieldId AS text_field_id
	,textvalues.label AS text_label
	,textvalues.value AS text_value
	,boolvalues.id AS bool_value_id
	,boolvalues.fieldId AS bool_field_id
	,boolvalues.label AS bool_label
	,boolvalues.value AS bool_value
	,datevalues.id AS date_value_id
	,datevalues.fieldId AS date_field_id
	,datevalues.label AS date_label 
	,datevalues.value AS date_value
	,numbervalues.id AS number_value_id
	,numbervalues.fieldId AS number_field_id
	,numbervalues.label AS number_label
	,numbervalues.value AS number_value
	,enumvalues.id AS enum_value_id
	,enumvalues.fieldId AS enum_field_id
	,enumvalues.label AS enum_label
	,enumvalues.value AS enum_value
FROM @formValueIds formvalues
LEFT JOIN @textValueIds textvalues ON 
	textvalues.formvalueId = formvalues.id
LEFT JOIN @boolValueIds boolvalues ON 
	boolvalues.formvalueId = formvalues.id	
LEFT JOIN @dateValueIds datevalues ON 
	datevalues.formvalueId = formvalues.id
LEFT JOIN @numberValueIds numbervalues ON 
	numbervalues.formvalueId = formvalues.id
LEFT JOIN @enumValueIds enumvalues ON 
	enumvalues.formvalueId = formvalues.id
)
SELECT DISTINCT * FROM processViewTableResultData
WHERE
	processViewTableResultData.patientId IN {PATIENTIDS}
	AND ((text_label IS NOT NULL
		AND text_value IS NOT NULL)
	OR (bool_label IS NOT NULL
		AND bool_value IS NOT NULL)
	OR (date_label IS NOT NULL
		AND date_value IS NOT NULL)
	OR (number_label IS NOT NULL
		AND number_value IS NOT NULL)
	OR (enum_label IS NOT NULL
		AND enum_value IS NOT NULL))
ORDER BY processViewTableResultData.formposition'
EXEC sp_executesql @sql
