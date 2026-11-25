DECLARE @formId UNIQUEIDENTIFIER = @p1;
DECLARE @fieldId UNIQUEIDENTIFIER = @p2;
DECLARE @optionName VARCHAR(256) = LOWER(@p3);

WITH SelectedField AS (
    SELECT TOP (1)
        field_row.id AS field_id,
        LOWER(field_row.field_type) AS field_type
    FROM fields field_row
    INNER JOIN form_fields ff
        ON ff.field_id = field_row.id
        AND ff.form_id = @formId
        AND ff.active = 1
    WHERE field_row.id = @fieldId
      AND field_row.active = 1
),
AuthorizedOption AS (
    SELECT TOP (1) option_row.id
    FROM field_options option_row
    INNER JOIN field_field_options field_link
        ON field_link.field_option_id = option_row.id
        AND field_link.field_id = @fieldId
        AND field_link.active = 1
    INNER JOIN form_field_options form_link
        ON form_link.field_option_id = option_row.id
        AND form_link.active = 1
    INNER JOIN form_fields ff
        ON ff.id = form_link.form_field_id
        AND ff.form_id = @formId
        AND ff.field_id = @fieldId
        AND ff.active = 1
    WHERE LOWER(option_row.option_name) = @optionName
      AND option_row.active = 1
),
UniqueValues AS (
    SELECT
        form_value.id AS form_value_id,
        field_row.field_type,
        text_value.value AS text_value,
        CAST(NULL AS bit) AS bool_value,
        CAST(NULL AS float) AS number_value,
        CAST(NULL AS datetime) AS datetime_value,
        CAST(NULL AS uniqueidentifier) AS enum_value
    FROM SelectedField field_row
    CROSS JOIN AuthorizedOption configured_option
    INNER JOIN form_values form_value
        ON form_value.form_id = @formId
        AND form_value.active = 1
    INNER JOIN text_values text_value
        ON text_value.form_value_id = form_value.id
        AND text_value.field_id = @fieldId
        AND text_value.active = 1
    WHERE field_row.field_type = 'str'

    UNION ALL

    SELECT
        form_value.id,
        field_row.field_type,
        CAST(NULL AS nvarchar(max)),
        bool_value.value,
        CAST(NULL AS float),
        CAST(NULL AS datetime),
        CAST(NULL AS uniqueidentifier)
    FROM SelectedField field_row
    CROSS JOIN AuthorizedOption configured_option
    INNER JOIN form_values form_value
        ON form_value.form_id = @formId
        AND form_value.active = 1
    INNER JOIN boolean_values bool_value
        ON bool_value.form_value_id = form_value.id
        AND bool_value.field_id = @fieldId
        AND bool_value.active = 1
    WHERE field_row.field_type = 'bool'

    UNION ALL

    SELECT
        form_value.id,
        field_row.field_type,
        CAST(NULL AS nvarchar(max)),
        CAST(NULL AS bit),
        number_value.value,
        CAST(NULL AS datetime),
        CAST(NULL AS uniqueidentifier)
    FROM SelectedField field_row
    CROSS JOIN AuthorizedOption configured_option
    INNER JOIN form_values form_value
        ON form_value.form_id = @formId
        AND form_value.active = 1
    INNER JOIN number_values number_value
        ON number_value.form_value_id = form_value.id
        AND number_value.field_id = @fieldId
        AND number_value.active = 1
    WHERE field_row.field_type IN ('int', 'integer', 'float')

    UNION ALL

    SELECT
        form_value.id,
        field_row.field_type,
        CAST(NULL AS nvarchar(max)),
        CAST(NULL AS bit),
        CAST(NULL AS float),
        datetime_value.start,
        CAST(NULL AS uniqueidentifier)
    FROM SelectedField field_row
    CROSS JOIN AuthorizedOption configured_option
    INNER JOIN form_values form_value
        ON form_value.form_id = @formId
        AND form_value.active = 1
    INNER JOIN datetime_values datetime_value
        ON datetime_value.form_value_id = form_value.id
        AND datetime_value.field_id = @fieldId
        AND datetime_value.active = 1
    WHERE field_row.field_type IN ('date', 'datetime')

    UNION ALL

    SELECT
        form_value.id,
        field_row.field_type,
        CAST(NULL AS nvarchar(max)),
        CAST(NULL AS bit),
        CAST(NULL AS float),
        CAST(NULL AS datetime),
        enum_value.enum_id
    FROM SelectedField field_row
    CROSS JOIN AuthorizedOption configured_option
    INNER JOIN form_values form_value
        ON form_value.form_id = @formId
        AND form_value.active = 1
    INNER JOIN enum_values enum_value
        ON enum_value.form_value_id = form_value.id
        AND enum_value.active = 1
    INNER JOIN enum_options enum_option
        ON enum_option.id = enum_value.enum_id
        AND enum_option.field_id = @fieldId
        AND enum_option.active = 1
    WHERE field_row.field_type = 'enum'
)
SELECT DISTINCT
    form_value_id,
    field_type,
    text_value,
    bool_value,
    number_value,
    datetime_value,
    enum_value
FROM UniqueValues;
