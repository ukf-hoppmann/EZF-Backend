DECLARE @cols NVARCHAR(MAX);

-- Spaltennamen für PIVOT
SELECT @cols = 
    STRING_AGG(QUOTENAME(columnLabel), ',')
    WITHIN GROUP (ORDER BY formPos, fieldPos)
FROM (
    SELECT DISTINCT
        flds.id AS columnLabel,         -- wichtig für die korrekte PIVOT Funktion über fieldId
        procfrms.form_position AS formPos,
        frmfields.field_position AS fieldPos
    FROM process_forms procfrms
    JOIN forms frms
        ON frms.id = procfrms.form_id
        AND frms.active = 1
    JOIN form_fields frmfields
        ON frmfields.form_id = procfrms.form_id
        AND frmfields.active = 1
    JOIN fields flds
        ON flds.id = frmfields.field_id
        AND flds.active = 1
    JOIN process_values pv
        ON pv.process_id = procfrms.process_id
    WHERE procfrms.process_id = @p1
      AND procfrms.active = 1
) final;
WITH aggregatedPivotColumns AS (
SELECT
    CAST(@cols AS NVARCHAR(MAX)) AS pivotColumns
)
SELECT * FROM aggregatedPivotColumns