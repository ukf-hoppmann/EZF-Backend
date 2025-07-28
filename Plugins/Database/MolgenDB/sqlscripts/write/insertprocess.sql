IF (NOT EXISTS (SELECT * FROM processes 
    WHERE
        process_name = @p1
        AND active = 1
    ))
    INSERT INTO processes (process_name, created_by, active)
        VALUES (@p1, @p2, 1)
ELSE
BEGIN
    UPDATE processes SET process_name = @p1
        WHERE
            process_name != @p1
            AND active = 1
END