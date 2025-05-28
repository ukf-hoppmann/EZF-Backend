IF (NOT EXISTS (SELECT * FROM users
    WHERE
            username = @p2
            AND first_name = @p3
            AND last_name = @p4
    ))
    INSERT INTO users (id, username, first_name, last_name, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5)