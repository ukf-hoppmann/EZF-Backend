use crate::{
    DataAccess::{ProcessReader::PatientReader::readProcessTable, SqlScripts::GetQueryExpression},
    InternalData::{process::DBProcess, users::DBUser},
};
use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchData;
use Entities::{
    Data::PatientProcess::Process, Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource::QueryType;

pub(crate) fn CreateTemplateProcessList(
    repository: &mut Box<CoreDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let processes = async_std::task::block_on(async {
        let result = readProcessTable(&userId, connector).await;
        result
    })?;

    for processItem in processes.iter() {
        let mut process = Box::new(Process::default());
        process.process_id = processItem.id.clone();
        process.process_name = processItem.process_name.as_ref().unwrap().clone();
        repository.molgenDbData.push(process);
    }

    Ok(processes)
}

// pub(crate) fn CreateCompleteFormlist(
//     expressions: &Vec<String>,
//     repository: &mut Box<CoreDataRepository>,
//     connector: &mut MssqlClient,
// ) -> anyhow::Result<Vec<DbState<DBProcess>>, WeldsError> {
//     let mut patientProcesses = Box::new(PatientProcesses::default());
//     let firstOption = expressions[0].split_once(':');
//     let first = firstOption.as_ref().unwrap();
//     let sqlScripts: Vec<_> = first.1.split(':').collect();

//     let processes = async_std::task::block_on(async {
//         let result = readProcessTable(connector).await;
//         result
//     })?;

//     let mut singlePatientExpression = String::default();
//     let mut formlistExpression = String::default();
//     let mut fieldlistExpression = String::default();

//     for expression in sqlScripts.iter() {
//         let expressionEnum = expression.parse::<QueryType>();
//         if let Ok(expr) = expressionEnum {
//             match expr {
//                 QueryType::QuerySinglePatient => {
//                     singlePatientExpression = GetQueryExpression(expression).unwrap();
//                 }
//                 QueryType::QueryPatientProcessForm => {
//                     formlistExpression = GetQueryExpression(expression).unwrap();
//                 }
//                 QueryType::QueryPatientProcessFormFields => {
//                     fieldlistExpression = GetQueryExpression(expression).unwrap();
//                 }
//                 _ => unimplemented!(),
//             }
//         }
//     }

//     if !first.0.is_empty() && first.0 != "*" {
//         patientProcesses.piz = first.0.to_string();
//         let results = fetchData::<SinglePatientResult>(
//             &singlePatientExpression,
//             &[&patientProcesses.piz],
//             connector,
//         )?;
//         patientProcesses.patient_id = results[0].patient_id.clone();
//     }

//     let mut procs = Vec::default();
//     for process in processes.iter() {
//         let formListResult =
//             fetchData::<FormListResult>(&formlistExpression, &[&process.id], connector)?;
//         let mut proc = Process::default();
//         proc.process_id = process.id.clone();
//         proc.process_name = process.process_name.clone().unwrap();
//         let mut forms = Vec::default();
//         for formResult in formListResult.iter() {
//             let fieldListResult = fetchData::<FieldListResult>(
//                 &fieldlistExpression,
//                 &[&formResult.form_id],
//                 connector,
//             )?;
//             let mut form = Form::default();
//             form.form_id = formResult.form_id.clone();
//             form.form_name = formResult.form_name.clone();
//             form.form_position = formResult.form_position;
//             let mut fields = Vec::default();
//             for fieldResult in fieldListResult.iter() {
//                 let mut field = Field::default();
//                 field.field_id = fieldResult.id.clone();
//                 field.field_name = fieldResult.field_name.clone();
//                 field.field_type = fieldResult.field_type.clone();
//                 field.field_order = fieldResult.field_order;
//                 field.field_mandatory = fieldResult.field_manatory;
//                 // if let Some(_patId) = fieldResult.pat_id.as_ref() {
//                 //     field.field_value = serde_json::json!(301166);
//                 // }
//                 fields.push(field);
//             }
//             form.form_fields = Some(fields);
//             forms.push(form);
//         }

//         if !forms.is_empty() {
//             proc.forms = Some(forms);
//         }
//         procs.push(proc);
//     }

//     patientProcesses.processes = Some(procs);
//     repository.molgenDbData.push(patientProcesses);

//     Ok(processes)
// }
