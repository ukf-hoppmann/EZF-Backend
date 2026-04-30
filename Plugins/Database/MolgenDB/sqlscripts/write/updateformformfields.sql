-- UPDATE form_form_fields SET active = 0, changed_at = SYSDATETIME()
--     WHERE
--         form_id = @p1
--         AND field_id = @p2
--         AND active = 1

WITH one_row AS (
    SELECT TOP (1) *
    FROM form_form_fields
    WHERE
        form_id = @p1
        AND field_id = @p2
        AND active = 1
    ORDER BY changed_at ASC -- oder DESC, oder nach ID
)
UPDATE one_row
SET active = 0,
    changed_at = SYSDATETIME();