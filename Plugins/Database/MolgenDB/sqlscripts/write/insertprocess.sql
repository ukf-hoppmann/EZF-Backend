IF (NOT EXISTS (SELECT * FROM processes 
    WHERE
        id = @p1
        AND process_name = @p2
        AND active = 1
    ))
    INSERT INTO processes (id, process_name, created_by, active)
        VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    DECLARE @existingProcessName NVARCHAR(255)
    SET @existingProcessName =
        (SELECT TOP 1 procs.process_name
        FROM processes AS procs
            WHERE
                id = @p1
                AND process_name = @p2
                AND active = 1)

    IF (@existingProcessName != @p2)
    BEGIN         
        UPDATE processes SET active = 0, changed_at = SYSDATETIME()
            WHERE
                id = @p1
                AND process_name = @existingProcessName
                AND active = 1

        INSERT INTO processes (id, process_name, created_by, active, created_at, changed_at)
            VALUES (NEWID(), @p2, @p3, 1, SYSDATETIME(), SYSDATETIME())
    END
END