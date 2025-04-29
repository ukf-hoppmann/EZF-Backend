IF (NOT EXISTS (SELECT * FROM users
    WHERE
            username = @p1
            AND first_name = @p2
            AND last_name = @p3
    ))
    INSERT INTO users (username, first_name, last_name, created_by)
        VALUES (@p1, @p2, @p3, @p4)