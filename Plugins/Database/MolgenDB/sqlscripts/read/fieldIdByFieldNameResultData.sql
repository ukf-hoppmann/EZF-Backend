WITH fieldIdByFieldNameResultData AS (
SELECT DISTINCT
	flds.id AS id
FROM fields flds
WHERE
	flds.field_name = @p1
    AND flds.field_type = @p2
    AND flds.created_by = @p3
    AND flds.active = 1
)
SELECT DISTINCT id FROM fieldIdByFieldNameResultData