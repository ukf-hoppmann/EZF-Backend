/*
 * Collection of key figures
 */


/*
 * Select all patients that have a Consent and aren't excluded
 */


DECLARE @finalIncludedPatients INT


DECLARE @includedPatientsList TABLE (includedPatId uniqueidentifier)
DECLARE @excludedPatientsList TABLE (excludedPatId uniqueidentifier)


BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Teilnahmeerklärung MV§64e' AND f.active = 1
	), 
	formValueIdList AS (
		SELECT d.form_value_id 
		FROM datetime_values d 
		WHERE d.field_id = (SELECT id FROM fieldId)
	)
	INSERT INTO @includedPatientsList (includedPatId) 
	SELECT fv.patient_id
	FROM form_values fv 
	WHERE fv.id in (SELECT form_value_id FROM formValueIdList) 
	AND fv.active = 1;
END


BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Keine Teilnahme am Modellvorhaben' AND f.active = 1
	), 
	formValueIdListExcluded AS (
		SELECT b.form_value_id  
		FROM boolean_values b 
		WHERE b.field_id = (SELECT id FROM fieldId)
	)
	INSERT INTO @excludedPatientsList (excludedPatId) 
	SELECT fv.patient_id FROM form_values fv
	WHERE fv.id in (SELECT form_value_id FROM formValueIdListExcluded) 
	AND fv.active = 1
END



BEGIN
	SELECT @finalIncludedPatients = 
	COUNT(includedPatId)
	FROM @includedPatientsList
	WHERE includedPatId NOT IN (
	   SELECT excludedPatId FROM @excludedPatientsList
	);
END


/*
 * Select all patients that are included
 */

DECLARE @numberOfCasesPresentedInMtb INT

BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Vorstellung MTB' AND f.active = 1
	), 
	formValueIdList AS (
		SELECT d.form_value_id 
		FROM datetime_values d 
		WHERE d.field_id = (SELECT id FROM fieldId)
	)
	SELECT @numberOfCasesPresentedInMtb =
		COUNT(DISTINCT fv.patient_id)
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END



/*
 * Select all patients wich have a report
 */


DECLARE @numberOfCasesWithReport INT
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Befund (inkl. Auswertung, Plausibilitätsprüfung)'
		AND f.active = 1
	), 
	formValueIdList AS (
		SELECT d.form_value_id 
		FROM datetime_values d 
		WHERE d.field_id = (SELECT id FROM fieldId)
	)
	SELECT @numberOfCasesWithReport =
		COUNT(DISTINCT fv.patient_id)
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END




/*
 * Select all patients with sequencing recomondation grouped by the recommondation
 */



DECLARE @plannedSequencingExtracts TABLE (
    enum_value_id UNIQUEIDENTIFIER,
    enum_id UNIQUEIDENTIFIER,
    form_value_id UNIQUEIDENTIFIER,
    enum_option NVARCHAR(MAX),
    patient_id UNIQUEIDENTIFIER,
    active BIT
);

	
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Sequenzierungsempfehlung' AND f.active = 1
	), 
	enumOptionId AS (
		SELECT eo.id, eo.enum_option
		FROM enum_options eo 
		WHERE eo.field_id = (SELECT id FROM fieldId) 
	),
	enumValuesWithPatients AS (
		SELECT 
			ev.id AS enum_value_id,
			ev.enum_id,
			ev.form_value_id,
			eo.enum_option,
			fv.patient_id,
			ev.active
		FROM enum_values ev
		JOIN enumOptionId eo ON ev.enum_id = eo.id
		JOIN form_values fv ON ev.form_value_id = fv.id
	)
	INSERT INTO @plannedSequencingExtracts
	SELECT * FROM enumValuesWithPatients;
	
END;

DECLARE 
	@plannedWgs INT,
	@plannedWes INT,
	@plannedTso INT;
BEGIN
	SELECT
		@plannedWgs = COUNT(DISTINCT CASE WHEN enum_option = 'WGS' THEN patient_id END),
		@plannedWes = COUNT(DISTINCT CASE WHEN enum_option = 'WES' THEN patient_id END),
		@plannedTso = COUNT(DISTINCT CASE WHEN enum_option = 'TSO500' THEN patient_id END)
	FROM @plannedSequencingExtracts
	WHERE active = 1;
END



/*
 * Select all actual sequenced patients grouped by sequencing types
 */

DECLARE @acutalSequencingExtracts TABLE (
    enum_value_id UNIQUEIDENTIFIER,
    enum_id UNIQUEIDENTIFIER,
    form_value_id UNIQUEIDENTIFIER,
    enum_option NVARCHAR(MAX),
    patient_id UNIQUEIDENTIFIER,
    active BIT
);

	
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Sequenzierung (WGS/WES/Panel, inkl. Prä-Analytik/Library)' AND f.active = 1
	), 
	enumOptionId AS (
		SELECT eo.id, eo.enum_option
		FROM enum_options eo 
		WHERE eo.field_id = (SELECT id FROM fieldId) 
	),
	enumValuesWithPatients AS (
		SELECT 
			ev.id AS enum_value_id,
			ev.enum_id,
			ev.form_value_id,
			eo.enum_option,
			fv.patient_id,
			ev.active
		FROM enum_values ev
		JOIN enumOptionId eo ON ev.enum_id = eo.id
		JOIN form_values fv ON ev.form_value_id = fv.id
	)
	INSERT INTO @acutalSequencingExtracts
	SELECT * FROM enumValuesWithPatients;
	
END;

DECLARE 
	@performedWgs INT,
	@performedWes INT,
	@performedTso INT;
BEGIN
	SELECT
		@performedWgs = COUNT(DISTINCT CASE WHEN enum_option = 'WGS' THEN patient_id END),
		@performedWes = COUNT(DISTINCT CASE WHEN enum_option = 'WES' THEN patient_id END),
		@performedTso = COUNT(DISTINCT CASE WHEN enum_option = 'TSO500' THEN patient_id END)
	FROM @acutalSequencingExtracts
	WHERE active = 1;
END




/*
 * Collect results
 */




SELECT 
	@finalIncludedPatients AS AnzahlEingeschlossenerPatienten,
	@numberOfCasesPresentedInMtb AS NumberOfCasesPresentedInMTB,
	@numberOfCasesWithReport AS NumberOfCasesWithReport,
	@plannedWgs AS AnzahlGeplanterWGS,
	@plannedWes AS AnzahlGeplanterWES,
	@plannedTso AS AnzahlGeplanterTSO500,
	@performedWgs AS AnzahlDurchgefuerterWGS,
	@performedWes AS AnzahlDurchgefuerterWES,
	@performedTso AS AnzahlDurchgefuerterTSO500;
	