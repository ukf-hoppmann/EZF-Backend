DECLARE @parentFormId UNIQUEIDENTIFIER = @p1;
DECLARE @parentFormValueId UNIQUEIDENTIFIER = @p2;
DECLARE @patientId UNIQUEIDENTIFIER = @p3;
DECLARE @processValueId UNIQUEIDENTIFIER = @p4;
DECLARE @processId UNIQUEIDENTIFIER = @p5;
DECLARE @includeInactive BIT = @p6;

WITH ChildValues AS (
    SELECT DISTINCT
        relation.form_value_id AS parent_form_value_id,
        relation.child_form_value_id,
        child_value.form_id,
        child_value.created_at
    FROM form_form_values relation
    INNER JOIN form_values parent_value ON parent_value.id = relation.form_value_id
    INNER JOIN form_values child_value ON child_value.id = relation.child_form_value_id
    INNER JOIN process_values process_value
        ON process_value.id = child_value.process_value_id
        AND process_value.patient_id = child_value.patient_id
    INNER JOIN fields parent_field
        ON parent_field.id = relation.field_id
        AND parent_field.active = 1
    INNER JOIN forms child_form
        ON child_form.id = child_value.form_id
        AND child_form.active = 1
    WHERE
        parent_value.form_id = @parentFormId
        AND relation.form_value_id = @parentFormValueId
        AND child_value.patient_id = @patientId
        AND child_value.process_value_id = @processValueId
        AND relation.active = 1
        AND parent_value.active = 1
        AND child_value.active = 1
        AND process_value.active = 1
),
FilteredForms AS (
    SELECT *
    FROM (
        SELECT
            form_row.*,
            ROW_NUMBER() OVER (
                PARTITION BY form_row.form_name
                ORDER BY form_row.changed_at DESC
            ) AS rn
        FROM forms form_row
        INNER JOIN ChildValues child ON child.form_id = form_row.id
        WHERE @includeInactive = 1 OR form_row.active = 1
    ) ranked
    WHERE rn = 1
),
EligibleProcess AS (
    SELECT *
    FROM (
        SELECT
            process_row.*,
            ROW_NUMBER() OVER (
                PARTITION BY process_row.id
                ORDER BY process_row.changed_at DESC
            ) AS rn
        FROM processes process_row
        WHERE process_row.id = @processId
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR (@includeInactive = 1 AND rn = 1)
),
FilteredProcessForms AS (
    SELECT *
    FROM (
        SELECT
            pf.*,
            ROW_NUMBER() OVER (PARTITION BY pf.id ORDER BY pf.changed_at DESC) AS rn
        FROM process_forms pf
        INNER JOIN EligibleProcess process_row ON process_row.id = pf.process_id
    ) ranked
    WHERE
        (@includeInactive = 0 AND active = 1)
        OR (@includeInactive = 1 AND rn = 1)
)
SELECT
    form_row.id AS form_id,
    form_row.form_name,
    form_row.form_label,
    COALESCE(pf.form_position, 0) AS form_position,
    form_row.active AS form_active,
    child.parent_form_value_id,
    child.child_form_value_id,
    child.created_at AS initial_created_at
FROM ChildValues child
INNER JOIN FilteredForms form_row ON form_row.id = child.form_id
LEFT JOIN FilteredProcessForms pf
    ON pf.form_id = form_row.id
    AND pf.process_id = @processId
ORDER BY form_position ASC;
