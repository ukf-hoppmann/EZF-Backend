DECLARE @requiredfield VARCHAR(256) = LOWER('REQUIRED_FIELD');
DECLARE @uniquefieldvalue VARCHAR(256) = LOWER('UNIQUE_FIELDVALUE');
DECLARE @childformvaluelabel VARCHAR(256) = LOWER('CHILD_FORMVALUE_LABEL');
DECLARE @singlechildformvalue VARCHAR(256) = LOWER('SINGLE_CHILD_FORMVALUE');

WITH fieldOptionsResultData AS (
    SELECT
        fo.id,
        fo.option_name,
        fo.active AS option_active,
        ffo.active AS field_option_active,
        ffo.field_id
    FROM field_field_options AS ffo
    INNER JOIN field_options AS fo
        ON fo.id = ffo.field_option_id
    INNER JOIN form_fields AS ff
        ON ff.field_id = ffo.field_id
    WHERE
        ff.field_id = @p1
        AND ff.form_id = @p2
        AND ffo.active = 1
)

SELECT
    fo.id,
    fo.option_name,
    CASE
        WHEN LOWER(fo.option_name) IN (
            @uniquefieldvalue,
            @requiredfield,
            @singlechildformvalue
        )
        THEN
            CASE
                WHEN fo.field_option_active = 1 THEN 'true'
                ELSE 'false'
            END

        WHEN LOWER(fo.option_name) = @childformvaluelabel
        THEN
            childFormValue.existing_values

        ELSE
            NULL
    END AS [value],
    fo.option_active AS active
FROM fieldOptionsResultData AS fo

OUTER APPLY (
    SELECT
        STRING_AGG(
            LOWER(CONVERT(NVARCHAR(256), ff_child.field_id)),
            ','
        ) AS existing_values
    FROM form_field_options AS ffo_child
    INNER JOIN form_fields AS ff_child
        ON ff_child.id = ffo_child.form_field_id
    WHERE
        ffo_child.field_option_id = fo.id
        AND ffo_child.active = 1
        AND ff_child.active = 1
) AS childFormValue

ORDER BY
    fo.option_name ASC;