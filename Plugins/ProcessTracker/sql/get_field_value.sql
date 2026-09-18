DECLARE @fieldId UNIQUEIDENTIFIER = @p1;
DECLARE @patientId UNIQUEIDENTIFIER = @p2;
DECLARE @processValueId UNIQUEIDENTIFIER = @p3;
DECLARE @formId UNIQUEIDENTIFIER = @p4;
DECLARE @formValueId UNIQUEIDENTIFIER = @p5;
DECLARE @fieldType VARCHAR(32) = UPPER(@p6);

SELECT TOP (1)
    CASE WHEN @fieldType = 'STR' THEN text_value.value ELSE NULL END AS text_value,
    CASE WHEN @fieldType = 'BOOL' THEN bool_value.value ELSE NULL END AS bool_value,
    CASE WHEN @fieldType IN ('INTEGER', 'FLOAT') THEN number_value.value ELSE NULL END AS number_value,
    CASE WHEN @fieldType IN ('DATE', 'DATETIME') THEN datetime_value.start ELSE NULL END AS datetime_value,
    CASE WHEN @fieldType = 'ENUM' THEN enum_option.id ELSE NULL END AS enum_value
FROM form_values fv
INNER JOIN process_values pv ON pv.id = fv.process_value_id
INNER JOIN processes process_row ON process_row.id = pv.process_id
OUTER APPLY (
    SELECT TOP (1) value_row.value
    FROM text_values value_row
    WHERE value_row.form_value_id = fv.id
      AND value_row.field_id = @fieldId
      AND value_row.active = 1
) text_value
OUTER APPLY (
    SELECT TOP (1) value_row.value
    FROM boolean_values value_row
    WHERE value_row.form_value_id = fv.id
      AND value_row.field_id = @fieldId
      AND value_row.active = 1
) bool_value
OUTER APPLY (
    SELECT TOP (1) value_row.value
    FROM number_values value_row
    WHERE value_row.form_value_id = fv.id
      AND value_row.field_id = @fieldId
      AND value_row.active = 1
) number_value
OUTER APPLY (
    SELECT TOP (1) value_row.start
    FROM datetime_values value_row
    WHERE value_row.form_value_id = fv.id
      AND value_row.field_id = @fieldId
      AND value_row.active = 1
) datetime_value
OUTER APPLY (
    SELECT TOP (1) option_row.id
    FROM enum_values value_row
    INNER JOIN enum_options option_row ON option_row.id = value_row.enum_id
    WHERE value_row.form_value_id = fv.id
      AND option_row.field_id = @fieldId
      AND value_row.active = 1
      AND option_row.active = 1
) enum_option
WHERE
    fv.id = @formValueId
    AND fv.patient_id = @patientId
    AND fv.process_value_id = @processValueId
    AND fv.form_id = @formId
    AND fv.active = 1
    AND pv.active = 1
    AND (@fieldType <> 'ENUM' OR process_row.active = 1);
