/*
  Run against the application database while a load test is active.

  Recommended:
    sqlcmd -S <server> -d <database> -E -i observe.sql

  The first result set is the live workload on this DB.
  The second shows the heaviest running statements.
*/

SET NOCOUNT ON;

SELECT
    DB_NAME() AS database_name,
    COUNT(*) AS user_sessions
FROM sys.dm_exec_sessions
WHERE is_user_process = 1
  AND database_id = DB_ID();

SELECT
    COUNT(*) AS running_requests,
    COALESCE(SUM(cpu_time), 0) AS sum_cpu_ms,
    COALESCE(SUM(total_elapsed_time - cpu_time), 0) AS estimated_wait_ms,
    COALESCE(MAX(total_elapsed_time), 0) AS max_elapsed_ms
FROM sys.dm_exec_requests
WHERE database_id = DB_ID();

SELECT TOP (20)
    r.session_id,
    s.login_name,
    r.status,
    r.command,
    r.cpu_time,
    r.total_elapsed_time,
    r.wait_type,
    r.wait_time,
    r.reads,
    r.writes,
    SUBSTRING(
        st.text,
        (r.statement_start_offset / 2) + 1,
        CASE
            WHEN r.statement_end_offset = -1 THEN LEN(CONVERT(nvarchar(max), st.text))
            ELSE (r.statement_end_offset - r.statement_start_offset) / 2 + 1
        END
    ) AS statement_text
FROM sys.dm_exec_requests r
INNER JOIN sys.dm_exec_sessions s
    ON s.session_id = r.session_id
OUTER APPLY sys.dm_exec_sql_text(r.sql_handle) st
WHERE r.database_id = DB_ID()
ORDER BY r.total_elapsed_time DESC;
