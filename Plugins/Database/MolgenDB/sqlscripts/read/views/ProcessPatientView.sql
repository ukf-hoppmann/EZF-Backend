CREATE OR ALTER VIEW dbo.ProcessPatientView AS
	WITH processPatients AS (
        SELECT DISTINCT patientId, primary_hospital_id, first_name, last_name, date_of_birth, sex, created_by, process_id, process_value_id FROM ProcessLabelView
    )
    SELECT DISTINCT * FROM processPatients;