SET NOCOUNT ON;
SET XACT_ABORT ON;

BEGIN TRY
    BEGIN TRANSACTION;

    DECLARE @ProcessValueId UNIQUEIDENTIFIER = @p1;
    DECLARE @DesiredActive BIT = @p2;
    DECLARE @PatientId UNIQUEIDENTIFIER;
    DECLARE @ProcessId UNIQUEIDENTIFIER;
    DECLARE @RequestedActive BIT;
    DECLARE @TargetProcessValueId UNIQUEIDENTIFIER;
    DECLARE @TargetActive BIT;

    /* The API only supplies process_value_id. Resolve the existing row's
       process scope internally so callers do not need patient_id/process_id. */
    SELECT
        @PatientId = pv.patient_id,
        @ProcessId = pv.process_id,
        @RequestedActive = pv.active
    FROM process_values AS pv WITH (UPDLOCK, HOLDLOCK)
    WHERE pv.id = @ProcessValueId;

    IF @PatientId IS NULL OR @ProcessId IS NULL
    BEGIN
        THROW 51301, 'The requested process value was not found.', 1;
    END;

    IF @DesiredActive = 0
    BEGIN
        /* Deactivation always affects only the explicitly addressed row. */
        UPDATE process_values
        SET
            active = 0,
            changed_at = SYSDATETIME()
        WHERE
            id = @ProcessValueId
            AND active = 1;

        SET @TargetProcessValueId = @ProcessValueId;
        SET @TargetActive = 0;
    END
    ELSE IF @RequestedActive = 1
    BEGIN
        /* Idempotent activation of a row that is already active. */
        SET @TargetProcessValueId = @ProcessValueId;
        SET @TargetActive = 1;
    END
    ELSE
    BEGIN
        /* Reactivate exactly one row: the newest inactive process value in
           the process scope resolved from the supplied process_value_id. */
        SELECT TOP (1)
            @TargetProcessValueId = pv.id
        FROM process_values AS pv WITH (UPDLOCK, HOLDLOCK)
        WHERE
            pv.patient_id = @PatientId
            AND pv.process_id = @ProcessId
            AND pv.active = 0
        ORDER BY pv.created_at DESC, pv.id DESC;

        IF @TargetProcessValueId IS NULL
        BEGIN
            THROW 51302, 'No inactive process value is available for reactivation.', 1;
        END;

        UPDATE process_values
        SET
            active = 1,
            changed_at = SYSDATETIME()
        WHERE
            id = @TargetProcessValueId
            AND active = 0;

        SET @TargetActive = 1;
    END;

    COMMIT TRANSACTION;

    SELECT
        @TargetProcessValueId AS process_value_id,
        @TargetActive AS active;
END TRY
BEGIN CATCH
    IF XACT_STATE() <> 0
    BEGIN
        ROLLBACK TRANSACTION;
    END;

    THROW;
END CATCH;
