-- DECLARE @tableName NVARCHAR(128) = @p1
-- DECLARE @sql NVARCHAR(MAX) = 'WITH tableRowCountResultData AS (
--     SELECT COUNT(*) AS counter FROM ' + QUOTENAME(@tableName) + ')
-- SELECT * FROM tableRowCountResultData'
-- EXEC sp_executesql @sql

DECLARE @selectclause NVARCHAR(MAX) = @p1
DECLARE @sql NVARCHAR(MAX) = 'WITH tableRowCountResultData AS (' + @selectclause + ')
SELECT COUNT(*) AS counter FROM tableRowCountResultData'
EXEC sp_executesql @sql