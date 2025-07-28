/*
 * Collection of key figures
 */


/*
 * Select all patients that have a Consent and aren't excluded
 */


DECLARE @finalIncludedPatients INT


DECLARE @includedPatientsList TABLE (includedPatId uniqueidentifier)
DECLARE @excludedPatientsList TABLE (excludedPatId uniqueidentifier)
DECLARE @patientsIntroducedInMtb TABLE (introducedInMtbPatId uniqueidentifier)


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
	WHERE f.field_name = 'Nicht-Teilnahme MV' AND f.active = 1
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
INSERT INTO @excludedPatientsList (excludedPatId)
SELECT patient_id FROM enumValuesWithPatients;

/*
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
*/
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
 * Select all paitents that were presented in the MTB
 */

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
	INSERT INTO @patientsIntroducedInMtb (introducedInMtbPatId) 
	SELECT DISTINCT fv.patient_id
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END

DECLARE @numberOfCasesPresentedInMTB INT;
BEGIN
	SELECT @numberOfCasesPresentedInMTB = COUNT(*) FROM @patientsIntroducedInMtb;
END




/*
 * Select all paitents that are included and presented at the mtb but then were excluded
 */

DECLARE @numberOfPatientsIncludedPresentedAndThenExcluded INT;
BEGIN
	SELECT @numberOfPatientsIncludedPresentedAndThenExcluded = COUNT(i.includedPatId)
	FROM @includedPatientsList i
	JOIN @patientsIntroducedInMtb m ON i.includedPatId = m.introducedInMtbPatId
	WHERE EXISTS (
	    SELECT 1
	    FROM @excludedPatientsList e
	    WHERE e.excludedPatId = i.includedPatId
	);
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
 * Gathre information about number of already billed patients
 */


DECLARE @numberOfBilledPatients INT
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'abgerechnet'
		AND f.active = 1
	), 
	formValueIdList AS (
		SELECT b.form_value_id 
		FROM boolean_values b
		WHERE b.field_id = (SELECT id FROM fieldId)
		AND b.active = 1
		AND b.value = 1
		
	)
	SELECT @numberOfBilledPatients =
		COUNT(DISTINCT fv.patient_id)
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END



/*
 * Collect number of patient whose data is send to KDK
 */

DECLARE @numberOfDataToKdk INT
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Daten an KDK'
		AND f.active = 1
	), 
	formValueIdList AS (
		SELECT d.form_value_id 
		FROM datetime_values d 
		WHERE d.field_id = (SELECT id FROM fieldId)
	)
	SELECT @numberOfDataToKdk =
		COUNT(DISTINCT fv.patient_id)
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END




/*
 * Collect number of patients whose data is send to GRZ
 */


DECLARE @numberOfDataToGrz INT
BEGIN
	WITH fieldId AS (
		SELECT f.id 
		FROM fields f 
		WHERE f.field_name = 'Daten an GRZ'
		AND f.active = 1
	), 
	formValueIdList AS (
		SELECT d.form_value_id 
		FROM datetime_values d 
		WHERE d.field_id = (SELECT id FROM fieldId)
	)
	SELECT @numberOfDataToGrz =
		COUNT(DISTINCT fv.patient_id)
	FROM form_values fv 
	WHERE fv.id IN (
		SELECT form_value_id FROM formValueIdList
	) 
	AND fv.active = 1;
END






/*
 * Collect results
 */




SELECT 
	@finalIncludedPatients AS AnzahlEingeschlossenerPatienten,
	@numberOfCasesPresentedInMTB AS NumberOfCasesPresentedInMTB,
	@numberOfCasesWithReport AS NumberOfCasesWithReport,
	@numberOfPatientsIncludedPresentedAndThenExcluded AS NumberOfPatientsIncludedPresentedAndThenExcluded,
	@plannedWgs AS AnzahlGeplanterWGS,
	@plannedWes AS AnzahlGeplanterWES,
	@plannedTso AS AnzahlGeplanterTSO500,
	@performedWgs AS AnzahlDurchgefuerterWGS,
	@performedWes AS AnzahlDurchgefuerterWES,
	@performedTso AS AnzahlDurchgefuerterTSO500,
	@numberOfBilledPatients AS NumberOfBilledPatients,
	@numberOfDataToKdk AS NumberOfDataToKdk,
	@numberOfDataToGrz AS NumberOfDataToGrz
	