IF (NOT EXISTS (SELECT * FROM processes
    WHERE
        process_name = @p1
    ))
    INSERT INTO processes (process_name, created_by)
        VALUES (@p1, @p2)