IF (NOT EXISTS (SELECT * FROM users
    WHERE
        username = @p2
    ))
    INSERT INTO users (id, username, first_name, last_name, api_key, created_by)
        VALUES (@p1, @p2, @p3, @p4, @p5, @p6)
ELSE
BEGIN
    UPDATE users SET first_name = @p3, last_name = @p4, api_key = @p5, changed_at = SYSDATETIME()
        WHERE
            id = @p1
            AND username = @p2
            AND ((first_name != @p3) OR (last_name != @p4) OR (api_key != @p5))
END