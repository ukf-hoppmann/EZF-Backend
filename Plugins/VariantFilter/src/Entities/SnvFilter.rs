/// Wire-format contract for the SNV filter request (`EZF-EFI-T-007`).
///
/// This module defines the typed `FilterSettings` POST payload described in
/// `docs/guides/variant-filter-contract.md`. It is the transport/REST-facing DTO layer only:
/// structural (de)serialization, `JsonSchema` for Swagger, and simple derive-based equality.
/// Business validation (operator arity, datatype matching, parent-role constraints, ...) is
/// implemented in `Plugins/VariantFilter/src/Application/filter_settings.rs`, which is allowed
/// to depend on these DTOs; the plugin's `Domain/` layer intentionally is not (see
/// `ARCH-PLUG-005` in `.harness/project-rules.md`) and works with its own pure types instead.
///
/// # Structures
///
/// - [`FilterSettings`]: the full POST payload (one canonical index patient, simple/complex/
///   custom filters).
/// - [`SimpleFilterParameter`]: explicit UI filters (panel/lookup genes, read depth, gnomAD
///   frequency, impact) that apply only to index variants.
/// - [`ComplexFilterParameter`]: the inheritance-mode (MOI) filter; parent UUIDs are optional
///   and select Index-only/Duo/Trio.
/// - [`CustomFilter`]: a generic column comparison (column, data type, operator, typed values).
///
/// # Enums
///
/// - [`ModeOfInheritance`]: `DOM` | `REC` | `COMP_HET`.
/// - [`ImpactSeverity`]: `HIGH` | `MED` | `LOW` | `MODIFIER`.
/// - [`CustomFilterDataType`]: the typed value kinds a `CustomFilter` may compare.
/// - [`CustomFilterOperator`]: the first supported operator set.
/// - [`CustomFilterValue`]: one typed comparison value.
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use uuid::Uuid;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModeOfInheritance {
    #[default]
    Dom,
    Rec,
    CompHet,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum ImpactSeverity {
    #[default]
    High,
    Med,
    Low,
    Modifier,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CustomFilterDataType {
    #[default]
    Integer,
    Float,
    String,
    Boolean,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CustomFilterOperator {
    #[default]
    Equals,
    In,
    GreaterThan,
    GreaterOrEqual,
    LessThan,
    LessOrEqual,
    Between,
}

/// One typed comparison value for a [`CustomFilter`]. Every value carried in
/// `CustomFilter::values` must match the filter's declared `data_type`; that cross-check is
/// business validation, not something `serde`/`schemars` can express structurally.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CustomFilterValue {
    Integer(i64),
    Float(f64),
    String(String),
    Boolean(bool),
}

/// Explicit UI filters. Each `is_*_filter` flag gates the corresponding value(s); a filter with
/// its flag set to `false` is inactive regardless of the value fields. Panel/lookup gene lists
/// are compared against `hugo_symbol` (see the contract's "Derived simple-filter values"
/// section) as a set intersection, not `CustomFilter` instances.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SimpleFilterParameter {
    pub is_cnv_change_filter: bool,
    pub min_cnv_gain: Option<i64>,
    pub min_cnv_loss: Option<i64>,

    pub is_panel_filter: bool,
    pub panel_gene_set: Vec<String>,

    pub is_lookup_filter: bool,
    pub lookup_gene_set: Vec<String>,

    pub is_read_depth_filter: bool,
    pub min_read_depth: Option<i64>,

    pub is_gnomad_filter: bool,
    /// Fractional frequency in the inclusive range `0.0..=1.0`.
    pub max_frequency: Option<f64>,

    pub is_impact_filter: bool,
    pub impact_set: Vec<ImpactSeverity>,
}

/// The inheritance-mode (MOI) filter. `paternal_uuid`/`maternal_uuid` are optional: no parent
/// selects Index-only, one parent selects Duo, both select Trio. `stringent` gates the
/// gene-MOI check (`docs/guides/variant-filter-contract.md`, "Gene-MOI and Stringent") and is a
/// complex-filter option, not a simple filter.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComplexFilterParameter {
    #[schemars(with = "Option<String>")]
    pub paternal_uuid: Option<Uuid>,
    #[schemars(with = "Option<String>")]
    pub maternal_uuid: Option<Uuid>,
    pub mode_of_inheritance: ModeOfInheritance,
    pub check_for_denovo: bool,
    pub paternal_disease_known: bool,
    pub maternal_disease_known: bool,
    pub stringent: bool,
    /// Reserved for a later CNV extension; has no evaluation path until CNV data exists.
    pub include_cnvs: bool,
}

/// A generic column comparison. The UI may only select `filter_column` from the known-column
/// list supplied by the backend; the backend still validates that the selected column exists.
/// String comparisons are case-insensitive in the first release.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CustomFilter {
    pub filter_column: String,
    pub data_type: CustomFilterDataType,
    pub operator: CustomFilterOperator,
    pub values: Vec<CustomFilterValue>,
}

/// The full typed POST payload. Exactly one canonical index patient. Simple filters apply only
/// to index variants. All active filters (simple, custom, complex) are combined with AND in
/// this first release; the contract must permit a later OR extension without breaking this
/// shape (see `docs/guides/variant-filter-contract.md`, "Evaluation order").
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FilterSettings {
    #[schemars(with = "String")]
    pub index_uuid: Uuid,
    pub simple_filter_parameter: SimpleFilterParameter,
    pub complex_filter_parameter: ComplexFilterParameter,
    pub custom_filters: Vec<CustomFilter>,
}

/// The filter response. Keeps the unfiltered variant *shape* (`raw_data` has the same structure
/// `SnvCacheResponse::raw_data` does) but contains only the variants that survived filtering;
/// pagination over this result is a separate later concern (`EZF-EFI-T-009`).
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FilterResultResponse {
    pub kept_variant_count: usize,
    pub raw_data: Value,
}
