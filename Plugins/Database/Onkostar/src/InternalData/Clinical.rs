use super::{ Scheme::ResultData, SqlScripts };
/// Represents a date without a timezone or time-of-day information.
///
/// `NaiveDate` is part of the `chrono` crate and is used for calendar dates
/// (year, month, day) without any timezone or offset. It is useful for
/// representing birthdays, anniversaries, or any date where the time is not
/// relevant.
///
/// # Examples
///
/// ```
/// use chrono::NaiveDate;
///
/// let date = NaiveDate::from_ymd_opt(2024, 6, 1).unwrap();
/// assert_eq!(date.year(), 2024);
/// assert_eq!(date.month(), 6);
/// assert_eq!(date.day(), 1);
/// ```
use chrono::NaiveDate;
use serde::{ Deserialize, Serialize };
use welds::connections::mysql::MysqlClient;
use Common::Database::MySqlWorker::{ fetchData, BuildSqlExpression };

pub(crate) fn GetConferenceDate(
    piz: Option<&String>,
    connector: &mut MysqlClient
) -> Option<NaiveDate> {
    let mut resourceOption = SqlScripts::Assets::get(SqlScripts::WHERECLAUSE_PATIENT_ID);
    if let Some(resource) = resourceOption.as_ref() {
        let ref expression = std::str::from_utf8(resource.data.as_ref()).unwrap().to_string();
        let whereClauseResultResult = BuildSqlExpression(Some(expression), vec![piz.unwrap()]);
        if let Ok(whereClause) = whereClauseResultResult.as_ref() {
            resourceOption = SqlScripts::Assets::get(SqlScripts::PIZ_LIST);
            if let Some(resource) = resourceOption.as_ref() {
                let ref expression = std::str
                    ::from_utf8(resource.data.as_ref())
                    .unwrap()
                    .to_string();
                let results = fetchData::<ResultData>(
                    Some(expression),
                    Some(whereClause),
                    None,
                    connector
                );
                if let Ok(resultData) = results.as_ref() {
                    if let Some(result) = resultData.first() {
                        return result.conferencedate;
                    }
                }
            }
        }
    }

    None
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Stammdaten {
    pub patienten_id: Option<String>,
    pub geschlecht: Option<String>,
    pub geburtsdatum: Option<NaiveDate>,
    pub todesdatum: Option<NaiveDate>,
    pub krankenkasse: Option<String>,
    pub bezeichnung_kk: Option<String>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Einwilligung {
    pub status: Option<bool>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize)]
pub(crate) struct Krankenkasse {
    pub krankenkassennummer: Option<String>,
    pub bezeichnung: Option<String>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
//#[diesel(table_name = dk_cccf_zpm_tumorkonferenz)]
pub(crate) struct MTBBehandlungsEpisode {
    pub anmeldedatum: Option<NaiveDate>,
}

#[derive(Default, Serialize, Clone, PartialEq, Debug, Deserialize)]
pub(crate) struct Diagnosen {
    pub diagnosecodes: DiagnoseData,
    pub whogradZNS: Option<Stadien>,
    pub tumorausbreitung: Option<Tumorausbreitung>,
    pub diagnose_verwandte: Vec<Verwandte>,
    pub vorherige_therapielinien: Option<LetzteLeitlinienTherapie>,
    pub ecog_status: Option<EcogStatus>,
    pub histologie: Option<Histologie>,
    pub tumorproben: Vec<Tumorprobe>,
    pub therapieplaene: Vec<Therapieplan>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DiagnoseData {
    #[serde(skip)]
    pub tumor_identifier: Option<i32>,
    pub datum: Option<NaiveDate>,
    pub icd_10_code: Option<String>,
    pub icd_10: Option<String>,
    #[serde(skip)]
    pub icd_10_propcat: Option<i32>,
    pub icd_o3_lokalisation_code: Option<String>,
    pub icd_o3_lokalisation: Option<String>,
    #[serde(skip)]
    pub icd_o3_lokalisation_propcat: Option<i32>,
    pub icd_o3_morphologie_code: Option<String>,
    pub icd_o3_morphologie: Option<String>,
    #[serde(skip)]
    pub icd_o3_morphologie_propcat: Option<i32>,
}

#[derive(Default, Serialize, Clone, PartialEq, Debug, Deserialize)]
pub(crate) struct Stadien {
    pub stadium: Stadium,
    pub whogradZNS: Vec<WhoGradZNS>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Stadium {
    #[serde(skip)]
    pub id: Option<i32>,
    pub datum: Option<NaiveDate>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct WhoGradZNS {
    #[serde(skip)]
    pub id: Option<i32>,
    pub klassifikation: Option<String>,
    pub wert: Option<String>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tumorausbreitung {
    pub zeitpunkt: Option<NaiveDate>,
    pub gesamtbeurteilung: Option<String>,
    pub ausbreitung_primaertumor: Option<String>,
    #[serde(skip)]
    pub ausbreitung_primaertumor_propcat: Option<i32>,
    pub residual_primaertumor: Option<String>,
    #[serde(skip)]
    pub residual_primaertumor_propcat: Option<i32>,
    pub ausbreitung_regionale_lk: Option<String>,
    #[serde(skip)]
    pub ausbreitung_regionale_lk_propcat: Option<i32>,
    pub residual_regionale_lk: Option<String>,
    #[serde(skip)]
    pub residual_regionale_lk_propcat: Option<i32>,
    pub ausbreitung_fernmetastase: Option<String>,
    #[serde(skip)]
    pub ausbreitung_fernmetastase_propcat: Option<i32>,
    pub residual_fernmetastase: Option<String>,
    #[serde(skip_serializing)]
    pub residual_fernmetastase_propcat: Option<i32>,
}

#[derive(Clone, Serialize, PartialEq, Debug, Deserialize)]
pub(crate) struct Verwandte {
    pub familienanamnesen: VerwandteData,
    pub diagnose: Vec<Begleiterkrankung>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct VerwandteData {
    #[serde(skip)]
    pub id: Option<i32>,
    pub familienanamnese: Option<String>,
    #[serde(skip)]
    pub familienanamnese_propcat: Option<i32>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Begleiterkrankung {
    pub diagnose_verwandte_code: Option<String>,
    pub diagnose_verwandte: Option<String>,
    #[serde(skip)]
    pub diagnose_verwandte_propcat: Option<i32>,
}

#[derive(Default, Clone, Serialize, Debug, PartialEq, Deserialize)]
pub(crate) struct LetzteLeitlinienTherapie {
    pub vorherige_therapielinie: LetzteLeitlinienTherapieData,
    pub wirkstoffe: Vec<Wirkstoffe>,
    pub response_befund: Option<ResponseBefund>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct LetzteLeitlinienTherapieData {
    #[serde(skip)]
    pub id: Option<i32>,
    //  #[serde(skip_serializing)]
    pub datum: Option<NaiveDate>,
    pub anfang: Option<NaiveDate>,
    pub ende: Option<NaiveDate>,
    pub grund_abbruch: Option<String>,
    #[serde(skip)]
    pub grund_abbruch_propcat: Option<i32>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct EcogStatus {
    pub zeitpunkt: Option<NaiveDate>,
    pub wert: Option<String>,
    #[serde(skip)]
    pub wert_propcat: Option<i32>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Histologie {
    pub erstellungsdatum: Option<NaiveDate>,
    pub massgeblicher_befund: Option<String>,
    #[serde(skip)]
    pub massgeblicher_befund_propcat: Option<i32>,
    pub anmerkungen: Option<String>,
}

#[derive(Default, Serialize, Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct Tumorprobe {
    pub tumorprobe: TumorprobeData,
    pub molekular_pathologie_befund: Option<MolekularPathologieBefund>,
    pub tumorzellgehalt: Option<Tumorzellgehalt>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct TumorprobeData {
    #[serde(skip)]
    pub id: Option<i32>,
    #[serde(skip)]
    pub befunddatum: Option<NaiveDate>,
    pub probenart: Option<String>,
    #[serde(skip)]
    pub probenart_propcat: Option<i32>,
    pub lokalisation: Option<String>,
    #[serde(skip)]
    pub lokalisation_propcat: Option<i32>,
    pub entnahmedatum: Option<NaiveDate>,
    pub entnahmemethode: Option<String>,
    #[serde(skip)]
    pub entnahmemethode_propcat: Option<i32>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct MolekularPathologieBefund {
    #[serde(skip)]
    pub fachabteilung: Option<i32>,
    pub abteilung: Option<String>,
    pub erstellungdatum: Option<NaiveDate>,
    pub text: Option<String>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize)]
pub(crate) struct Organisation {
    pub identifikation: Option<i32>,
    pub beschreibung: Option<String>,
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Tumorzellgehalt {
    pub wert: Option<f64>,
}

#[derive(Default, Clone, Serialize, Debug, PartialEq, Deserialize)]
pub(crate) struct Therapieplan {
    pub therapieplan: TherapieplanData,
    pub therapieempfehlungen: Vec<Therapieempfehlung>,
    pub follow_up: Vec<FollowUp>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct TherapieplanData {
    #[serde(skip)]
    pub molekular_tumorboard_id: Option<i32>,
    pub erstellungsdatum: Option<NaiveDate>,
    pub leitlinienbehandlungsstatus: Option<String>,
    #[serde(skip)]
    pub leitlinienbehandlungsstatus_propcat: Option<i32>,
}

#[derive(Default, Clone, Serialize, Debug, Deserialize, PartialEq)]
pub(crate) struct Therapieempfehlung {
    pub therapieempfehlung: TherapieempfehlungData,
    pub evidenzlevel: Option<Evidenzlevel>,
    pub molekulare_alterationen: Option<MolekularAlterationen>,
    pub empfehlungen: Vec<Empfehlung>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct TherapieempfehlungData {
    #[serde(skip)]
    pub id: Option<i32>,
    pub protokollauszug: Option<String>,
    pub kein_target: Option<bool>,
    pub wirkstoff1: Option<String>,
    #[serde(skip)]
    pub wirkstoff1_propcat: Option<i32>,
    pub wirkstoff2: Option<String>,
    #[serde(skip)]
    pub wirkstoff2_propcat: Option<i32>,
    pub wirkstoff3: Option<String>,
    #[serde(skip)]
    pub wirkstoff3_propcat: Option<i32>,
    pub wirkstoff4: Option<String>,
    #[serde(skip)]
    pub wirkstoff4_propcat: Option<i32>,
    pub wirkstoff5: Option<String>,
    #[serde(skip)]
    pub wirkstoff5_propcat: Option<i32>,
    pub prioritaet: Option<String>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Evidenzlevel {
    pub graduierung_code: Option<String>,
    pub graduierung: Option<String>,
    #[serde(skip)]
    pub graduierung_propcat: Option<i32>,
    #[serde(skip)]
    pub graduierungzusatz_propcat: Option<i32>,
    pub zusatz: Option<String>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct MolekularAlterationen {
    pub ergebnis: Option<String>,
    #[serde(skip)]
    pub ergebnis_propcat: Option<i32>,
    pub r#gen: Option<String>,
    pub variante: Option<String>,
}

#[derive(Default, Clone, Serialize, Debug, PartialEq, Deserialize)]
pub(crate) struct Empfehlung {
    pub empfehlung_zu: EmpfehlungData,
    pub studie_intern: Option<StudieIntern>,
    pub systemische_therapie: Vec<SystemischeTherapie>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct EmpfehlungData {
    #[serde(skip)]
    pub therapie_id: Option<i32>,
    pub empfehlung: Option<String>,
    #[serde(skip)]
    pub empfehlung_propcat: Option<i32>,
    pub nct_nummer: Option<String>,
    pub studie: Option<String>,
    pub externe_studie: Option<bool>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct StudieIntern {
    #[serde(skip)]
    pub id: Option<i32>,
    pub studiennummer: Option<String>,
    #[serde(skip)]
    pub code: Option<String>,
    pub nct_nummer: Option<String>,
}

#[derive(Default, Clone, Serialize, Debug, PartialEq, Deserialize)]
pub(crate) struct SystemischeTherapie {
    pub systemische_therapie: SystemischeTherapieData,
    pub wirkstoffe: Vec<Wirkstoffe>,
    pub response_befund: Vec<ResponseBefund>,
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct SystemischeTherapieData {
    #[serde(skip)]
    pub id: Option<i32>,
    pub erfassungsdatum: Option<NaiveDate>,
    pub ecog_vor_therapiebeginn: Option<String>,
    #[serde(skip)]
    pub ecog_vor_therapiebeginn_propcat: Option<i32>,
    pub bemerkungen: Option<String>,
    pub status: Option<String>,
    #[serde(skip)]
    pub status_propcat: Option<i32>,
    pub grund_nicht_umgesetzte_therapie: Option<String>,
    #[serde(skip)]
    pub grund_nicht_umgesetzte_therapie_propcat: Option<i32>,
    pub anfang: Option<NaiveDate>,
    pub ende: Option<NaiveDate>,
    pub beendigungsstatus: Option<String>,
    #[serde(skip)]
    pub beendigungsstatus_propcat: Option<i32>,
    pub grund_abbruch: Option<String>,
    #[serde(skip)]
    pub grund_abbruch_propcat: Option<i32>,
    pub sonstige_gruende_abbruch: Option<String>,
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Wirkstoffe {
    pub wirkstoffe: Option<String>,
    #[serde(skip)]
    pub wirkstoffe_propcat: Option<i32>,
}

#[derive(Default, Clone, Serialize, Debug, Deserialize, PartialEq)]
pub(crate) struct FollowUp {
    pub antrag: AntragKostenuebernahme,
    pub antwort: Vec<AntwortKostenuebernahme>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct AntragKostenuebernahme {
    #[serde(skip)]
    pub id: Option<i32>,
    pub austellungsdatum: Option<NaiveDate>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct AntwortKostenuebernahme {
    pub datum: Option<NaiveDate>,
    pub status: Option<String>,
    #[serde(skip)]
    pub status_propcat: Option<i32>,
    pub grund: Option<String>,
    #[serde(skip)]
    pub grund_propcat: Option<i32>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ResponseBefund {
    pub zeitpunkt: Option<NaiveDate>,
    pub gesamtbeurteilung: Option<String>,
}
