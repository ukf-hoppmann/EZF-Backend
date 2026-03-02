DECLARE @includeInactive BIT = @p1;

-- Form auswählen
WITH FilteredForms AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY form_name
                ORDER BY changed_at DESC
            ) rn
        FROM forms
        WHERE 
            id = @p2
            AND (@includeInactive = 1 OR active = 1)
    ) f
    WHERE rn = 1
),

-- Felder filtern und pro Feldname die letzte Version auswählen
FilteredFields AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY field_name   -- pro Feldname nur eine Version
                ORDER BY changed_at DESC
            ) rn
        FROM fields
        WHERE (@includeInactive = 1 OR active = 1)
    ) fld
    WHERE rn = 1
),

-- Form-Felder Beziehung filtern
FilteredFormFields AS (
    SELECT *
    FROM (
        SELECT *,
            ROW_NUMBER() OVER (
                PARTITION BY id
                ORDER BY changed_at DESC
            ) rn
        FROM form_fields
        WHERE form_id = @p2
          --AND (@includeInactive = 1 OR active = 1)
    ) ff
    WHERE rn = 1
),

-- Finale Auswahl mit deduplizierung nach field_name
fieldListResultData AS (
    SELECT
        fld.id,
        fld.field_name,
        fld.field_label,
        fld.field_type,
        ff.field_mandatory,
        ff.field_position AS field_order,
        fld.active,
        ROW_NUMBER() OVER (
            PARTITION BY fld.field_name      -- hier deduplizieren nach field_name
            ORDER BY ff.field_position ASC   -- oder changed_at DESC falls Position egal
        ) rn_name
    FROM FilteredFormFields ff
    INNER JOIN FilteredForms f
        ON f.id = ff.form_id
    INNER JOIN FilteredFields fld
        ON fld.id = ff.field_id
)

SELECT
    id,
    field_name,
    field_label,
    field_type,
    field_mandatory,
    field_order,
    active
FROM fieldListResultData
WHERE rn_name = 1
ORDER BY field_order ASC;