IF (NOT EXISTS (SELECT * FROM processes 
    WHERE
        id = @p1
        AND active = 1
    ))
    INSERT INTO processes (id, process_name, created_by, active)
        VALUES (@p1, @p2, @p3, 1)
ELSE
BEGIN
    UPDATE processes SET process_name = @p2
        WHERE
            id = @p1
            AND process_name != @p2
            AND active = 1
END