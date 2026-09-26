/*
 * Parallel PatientManager implementation of the legacy SINGLEUSER database operation.
 *
 * Parameter contract:
 *   @p1 system user name
 *   @p2 effective authenticated/effective username
 *   @p3 isSystemUser
 *   @p4 user id
 *   @p5 first name
 *   @p6 last name
 *   @p7 generated API key
 *
 * The legacy UserUpdater executes the insert-user script for both regular and system users.
 * That script updates an existing matching record first and inserts it when no row was affected.
 */

SET NOCOUNT ON;

DECLARE @systemUserId UNIQUEIDENTIFIER = (
    SELECT TOP 1 id
    FROM users
    WHERE username LIKE (@p1 + '%')
);

DECLARE @createdBy UNIQUEIDENTIFIER = @p4;
IF @p3 = CAST(0 AS BIT) AND @systemUserId IS NOT NULL
BEGIN
    SET @createdBy = @systemUserId;
END

DECLARE @usernameKey NVARCHAR(255);
SET @usernameKey = LEFT(@p2, CHARINDEX(N',', @p2 + N',') - 1);

UPDATE users
SET
    username   = @p2,
    first_name = @p5,
    last_name  = @p6,
    api_key    = @p7,
    changed_at = SYSDATETIME()
WHERE
    LEFT(username, CHARINDEX(N',', username + N',') - 1) COLLATE Latin1_General_100_CI_AS = @usernameKey COLLATE Latin1_General_100_CI_AS
    AND first_name = @p5
    AND last_name = @p6;

IF @@ROWCOUNT = 0
BEGIN
    INSERT INTO users
    (
        id,
        username,
        first_name,
        last_name,
        api_key,
        created_by
    )
    VALUES (
        @p4,
        @p2,
        @p5,
        @p6,
        @p7,
        @createdBy
    );
END;
