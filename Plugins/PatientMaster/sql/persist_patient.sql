/*
 * PatientMaster-owned patient persistence SQL executed through the neutral database capability.
 *
 * Parameter contract:
 *   @p1 username
 *   @p2 isNew
 *   @p3 patient id
 *   @p4 first name
 *   @p5 last name
 *   @p6 primary hospital id
 *   @p7 date of birth (DATE or NULL)
 *   @p8 sex (m/f/u)
 *   @p9 identifiers JSON array/null
 *
 * The complete write is executed as one database transaction by GenericDatabase.
 */

SET NOCOUNT ON;

BEGIN TRY
    DECLARE @userId UNIQUEIDENTIFIER = (
        SELECT TOP 1 id
        FROM users
        WHERE username LIKE (@p1 + '%')
    );

    IF @userId IS NULL
        THROW 50001, 'user not found', 1;

    IF @p2 = CAST(1 AS BIT)
    BEGIN
        IF NOT EXISTS (
            SELECT *
            FROM patients
            WHERE primary_hospital_id = @p6
        )
        BEGIN
            INSERT INTO patients
                (id, first_name, last_name, primary_hospital_id, date_of_birth, sex, created_by)
            VALUES
                (@p3, @p4, @p5, @p6, @p7, @p8, @userId);
        END
        ELSE
        BEGIN
            UPDATE patients
            SET first_name = @p4,
                last_name = @p5,
                primary_hospital_id = @p6,
                date_of_birth = @p7,
                sex = @p8,
                changed_at = SYSDATETIME()
            WHERE id = @p3
              AND ((first_name != @p4)
                OR (last_name != @p5)
                OR (primary_hospital_id != @p6)
                OR (date_of_birth != @p7)
                OR (sex != @p8));
        END
    END
    ELSE
    BEGIN
        IF EXISTS (
            SELECT *
            FROM patients
            WHERE id = @p3
        )
        BEGIN
            UPDATE patients
            SET first_name = @p4,
                last_name = @p5,
                primary_hospital_id = @p6,
                date_of_birth = @p7,
                sex = @p8,
                changed_at = SYSDATETIME()
            WHERE id = @p3;
        END
    END

    DECLARE @identifierType NVARCHAR(255);
    DECLARE @identifierValue NVARCHAR(MAX);

    DECLARE identifierCursor CURSOR LOCAL FAST_FORWARD FOR
        SELECT identifierType, identifierValue
        FROM OPENJSON(ISNULL(@p9, N'[]'))
        WITH (
            identifierType NVARCHAR(255) '$.type',
            identifierValue NVARCHAR(MAX) '$.value'
        );

    OPEN identifierCursor;
    FETCH NEXT FROM identifierCursor INTO @identifierType, @identifierValue;

    WHILE @@FETCH_STATUS = 0
    BEGIN
        IF EXISTS (
            SELECT *
            FROM patient_identifiers
            WHERE patient_id = @p3
              AND [type] = @identifierType
        )
        BEGIN
            UPDATE patient_identifiers
            SET [value] = @identifierValue
            WHERE patient_id = @p3
              AND [type] = @identifierType
              AND value != @identifierValue;
        END
        ELSE
        BEGIN
            IF EXISTS (
                SELECT *
                FROM patient_identifiers
                WHERE patient_id = @p3
                  AND [type] != @identifierType
                  AND value = @identifierValue
            )
            BEGIN
                UPDATE patient_identifiers
                SET [type] = @identifierType,
                    changed_at = SYSDATETIME()
                WHERE patient_id = @p3
                  AND [type] != @identifierType
                  AND value = @identifierValue;
            END
            ELSE
            BEGIN
                IF NOT EXISTS (
                    SELECT *
                    FROM patient_identifiers
                    WHERE patient_id = @p3
                      AND [type] = @identifierType
                      AND value = @identifierValue
                )
                BEGIN
                    INSERT INTO patient_identifiers
                        (patient_id, [type], value, created_by)
                    VALUES
                        (@p3, @identifierType, @identifierValue, @userId);
                END
            END
        END

        FETCH NEXT FROM identifierCursor INTO @identifierType, @identifierValue;
    END

    CLOSE identifierCursor;
    DEALLOCATE identifierCursor;
END TRY
BEGIN CATCH
    IF CURSOR_STATUS('local', 'identifierCursor') >= 0
        CLOSE identifierCursor;
    IF CURSOR_STATUS('local', 'identifierCursor') >= -1
        DEALLOCATE identifierCursor;
    THROW;
END CATCH;
