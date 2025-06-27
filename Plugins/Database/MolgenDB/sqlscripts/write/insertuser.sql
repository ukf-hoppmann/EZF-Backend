IF (NOT EXISTS (SELECT * FROM users
    WHERE
        id = @p1
        AND username = @p2
    ))
    INSERT INTO users (id, username, first_name, last_name, api_key, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6)