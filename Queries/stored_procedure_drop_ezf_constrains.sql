CREATE OR ALTER PROCEDURE DropAllConstraintsForEZF
    @TableName SYSNAME,
    @SchemaName SYSNAME = 'dbo'
AS
BEGIN
    SET NOCOUNT ON;

    DECLARE @sql NVARCHAR(MAX) = '';

    -- Alle relevanten Constraints einsammeln
    SELECT @sql += 
        'ALTER TABLE ' 
        + QUOTENAME(@SchemaName) + '.' + QUOTENAME(@TableName)
        + ' DROP CONSTRAINT ' + QUOTENAME(obj.name) + ';' + CHAR(13)
    FROM sys.objects obj
    INNER JOIN sys.tables t 
        ON obj.parent_object_id = t.object_id
    INNER JOIN sys.schemas s
        ON t.schema_id = s.schema_id
    WHERE t.name = @TableName
      AND s.name = @SchemaName
      AND obj.type IN ('PK','F','UQ','C','D'); -- Primary, Foreign, Unique, Check, Default
 
    IF @sql <> ''
        EXEC sp_executesql @sql;
END