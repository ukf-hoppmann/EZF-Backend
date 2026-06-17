/// Builds a `Protocol` for loading the list of template processes.
///
/// # Arguments
///
/// * `params` - A string slice containing additional parameters for the protocol.
///
/// # Returns
///
/// * `Protocol` - The constructed protocol for loading template process lists.
use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };
use Infrastructure::Datasource::KindOfDatabase;
use UseCases::{ Operation::KindOfOperation, Protocol::Builder::{ Protocol, ProtocolBuilder } };

pub(crate) fn BuildTemplateProcessList(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::PROCESSLISTTEMPLATES,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildFormListByProcessId(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::FORMLISTBYPROCESSID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildFormFieldsByFormId(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::FORMFIELDSBYFORMID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildRecursiveFormFieldsByFormId(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::RECURSIVEFORMFIELDSBYFORMID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildFieldExtension(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::FIELDEXTENSION,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildProcessListByPatientId(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::PROCESSLISTBYPATIENTID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildViewByProcessIdRowCount(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::VIEWBYPROCESSIDROWCOUNT,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildViewByProcessId(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::VIEWBYPROCESSID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildPersistProcessForm(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::FORMBYPATIENTID,
        KindOfRepoType::PERSISTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Save,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildPersistRecursiveProcessForm(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::RECURSIVEFORMBYPATIENTID,
        KindOfRepoType::PERSISTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Save,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildProcessTemplateImporter(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::PROCSSTEMPLATEIMPORTER,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Save,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildDatasetImporter(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::DATASETIMPORTER,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Save,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildDatasetExporter(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::DATASETEXPORTER,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}

pub(crate) fn BuildPersistAllPatientsForAnalysis(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS,
        KindOfRepoType::PERSISTREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Save,
        &format!("{}|{}", KindOfDatabase::MolgenDB.to_string(), params)
    ).build()
}
