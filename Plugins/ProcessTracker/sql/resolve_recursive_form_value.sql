DECLARE @formId UNIQUEIDENTIFIER = @p1;
DECLARE @patientId UNIQUEIDENTIFIER = @p2;
DECLARE @processValueId UNIQUEIDENTIFIER = @p3;
DECLARE @parentFormValueId UNIQUEIDENTIFIER = @p4;
DECLARE @requestedChildFormValueId UNIQUEIDENTIFIER = @p5;

SELECT
    resolved.child_form_value_id,
    chosen.created_at AS initial_created_at
FROM (VALUES (1)) seed(value)
INNER JOIN process_values requested_process
    ON requested_process.id = @processValueId
INNER JOIN processes requested_definition
    ON requested_definition.id = requested_process.process_id
OUTER APPLY (
    SELECT TOP (1)
        relation.child_form_value_id
    FROM form_form_values relation
    INNER JOIN form_values child_value
        ON child_value.id = relation.child_form_value_id
    INNER JOIN fields parent_field
        ON parent_field.id = relation.field_id
        AND parent_field.active = 1
    INNER JOIN forms child_form
        ON child_form.id = child_value.form_id
        AND child_form.active = 1
    INNER JOIN process_values process_value
        ON process_value.id = child_value.process_value_id
        AND process_value.patient_id = child_value.patient_id
    WHERE
        relation.form_value_id = @parentFormValueId
        AND child_value.form_id = @formId
        AND child_value.patient_id = @patientId
        AND child_value.process_value_id = @processValueId
        AND relation.active = 1
        AND child_value.active = 1
        AND process_value.active = 1
    ORDER BY relation.child_form_value_id
) existing
CROSS APPLY (
    SELECT COALESCE(
        @requestedChildFormValueId,
        existing.child_form_value_id,
        NEWID()
    ) AS child_form_value_id
) resolved
LEFT JOIN form_values chosen
    ON chosen.id = resolved.child_form_value_id
    AND chosen.active = 1
WHERE
    requested_process.patient_id = @patientId
    AND requested_process.active = 1
    AND NULLIF(
        LTRIM(RTRIM(CONVERT(varchar(36), requested_definition.created_by))),
        ''
    ) IS NOT NULL;
