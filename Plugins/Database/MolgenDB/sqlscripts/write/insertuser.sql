DECLARE @UsernameKey NVARCHAR(255);

SET @UsernameKey =
    LEFT(@p2, CHARINDEX(N',', @p2 + N',') - 1);

IF (NOT EXISTS (SELECT * FROM users
WHERE
    LEFT(username, CHARINDEX(N',', username + N',') - 1) COLLATE Latin1_General_100_CI_AS = @UsernameKey COLLATE Latin1_General_100_CI_AS
    AND first_name = @p3
    AND last_name = @p4
))
INSERT INTO users
(
    id,
    username,
    first_name,
    last_name,
    api_key,
    created_by
)
VALUES (@p1, @p2, @p3, @p4, @p5, @p6);
