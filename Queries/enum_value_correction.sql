BEGIN
WITH DuplicateIDs AS (
    SELECT 
        form_value_id,
        MAX(created_at) AS latest_create_at, COUNT(*) AS count
    FROM 
        enum_values
    GROUP BY 
        form_value_id
    HAVING 
        COUNT(*) > 1
),
RowsToUpdate AS (
    SELECT 
        t.form_value_id, t.active, t.created_at, d.count
    FROM 
        enum_values t
    INNER JOIN 
        DuplicateIDs d ON t.form_value_id = d.form_value_id
    WHERE 
        t.created_at <= d.latest_create_at
        AND active = 1
)
UPDATE RowsToUpdate SET active = 0
END;

BEGIN
WITH DuplicateIDs AS (
    SELECT 
        form_value_id,
        MAX(created_at) AS latest_create_at, COUNT(*) AS count
    FROM 
        enum_values
    GROUP BY 
        form_value_id
    HAVING 
        COUNT(*) > 1
),
RowsToUpdate AS (
    SELECT 
        t.form_value_id, t.active, t.created_at, d.count
    FROM 
        enum_values t
    INNER JOIN 
        DuplicateIDs d ON t.form_value_id = d.form_value_id
    WHERE 
        t.created_at >= d.latest_create_at
)
UPDATE RowsToUpdate SET active = 1
END;
