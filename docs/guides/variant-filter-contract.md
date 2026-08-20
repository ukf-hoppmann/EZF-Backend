# Variant filter contract

## Scope

The first filtered-data release evaluates cached SNVs only. It does not load
or filter CNVs, fusions, or phase information. The application-layer
`filter_engine::run_filter` applies one typed `FilterSettings` request without
mutating the session-scoped SNV cache.

The first release returns a complete subset of the unfiltered variant
representation. A filter only keeps or removes variants; a successful
compound-heterozygous match keeps both variants in its pair. Pagination is a
separate later concern. It must reuse one complete filter evaluation through a
separate, user-scoped filtered-result cache and must not add a "last filter"
result to the immutable raw-data cache.

## Filter settings

The UI submits one typed `FilterSettings` object. It has one canonical index
patient ID. Simple filters apply only to index variants. Complex-filter parent
IDs are optional: no parent selects index-only, one parent selects Duo, and
both parents select Trio.

```text
FilterSettings {
  index_uuid
  simple_filter_parameter
  complex_filter_parameter
  custom_filters[]
}
```

`simple_filter_parameter` contains explicit UI settings such as panel genes,
lookup genes, read depth, public frequency, impact, and future CNV settings.
Explicit gene filters own a list of gene values and are not `CustomFilter`
instances. They initially compare `hugo_symbol`, but the field name remains
configurable so a later contract can compare `hgnc_id` instead. Two gene lists
match when their intersection is non-empty. The exact production storage form
of the gene annotation must be verified before release.

`CustomFilter` is a generic column comparison. It must contain a column, data
type, comparison operator, and the typed value or values required by that
operator. The first operator set is `equals`, `in`, `greater_than`,
`greater_or_equal`, `less_than`, `less_or_equal`, and `between`. The UI may
only select a column from the annotation names present in the loaded cache; the
backend still validates that the selected column exists. String comparisons are
case-insensitive in the first release. Missing values do not satisfy a normal
comparison; a later explicit `is_missing` operator may add that capability.

The POST schema is fixed as follows. Field names use `snake_case`, matching the
existing Rust/Serde API contracts. `max_frequency` is a fractional frequency
in the inclusive range `0.0..=1.0`; the request is rejected if it is outside
that range. `stringent` is a complex-filter option, not a Simple filter.

```text
FilterSettings {
  index_uuid: Uuid,
  simple_filter_parameter: {
    is_cnv_change_filter: bool, min_cnv_gain?: int, min_cnv_loss?: int,
    is_panel_filter: bool, panel_gene_set: [string],
    is_lookup_filter: bool, lookup_gene_set: [string],
    is_read_depth_filter: bool, min_read_depth?: int,
    is_gnomad_filter: bool, max_frequency?: float,
    is_impact_filter: bool, impact_set: [HIGH | MED | LOW | MODIFIER]
  },
  complex_filter_parameter: {
    paternal_uuid?: Uuid, maternal_uuid?: Uuid,
    mode_of_inheritance: DOM | REC | COMP_HET,
    check_for_denovo: bool,
    paternal_disease_known: bool, maternal_disease_known: bool,
    stringent: bool,
    include_cnvs: bool
  },
  custom_filters: [CustomFilter]
}

CustomFilter {
  filter_column: string, data_type: Integer | Float | String | Boolean,
  operator: equals | in | greater_than | greater_or_equal |
            less_than | less_or_equal | between,
  values: [typed value]
}
```

`equals` requires exactly one value, `in` one or more values, every ordered
numeric operator exactly one numeric value, and `between` exactly two numeric
values with inclusive bounds (`lower <= value <= upper`). Boolean filters only
allow `equals` or `in`. Every value must have the declared `data_type`.
`paternal_uuid` and `maternal_uuid` must name loaded patients; an unavailable
parent is a bad request. Selecting the index as a parent, or the same patient
twice as parents, is tolerated without a backend crash but remains a
semantically invalid UI selection.

## Cache layers

The current implementation has a session-scoped SNV cache and a separate,
short-lived filtered-result cache:

1. `SnvCache` stores the original, database-aligned `raw_data` together with
   the derived `variant_map`. `raw_data` is authoritative; `variant_map`
   contains stable occurrence IDs for patient/variant lookups and is rebuilt
   from the same dataset before atomic publication. Filtering must not mutate
   either part.
2. `FilteredResultCache` stores one successful complete filtered result for
   the active session, identified by the raw-load generation and a canonical
   `FilterSettings` fingerprint. It is prepared for a later paginated response
   without reevaluating complex filters.

`SnvCache` is atomically replaced by a successful new load and cleared when the
session ends. A successful filter evaluation atomically replaces the prior
`FilteredResultCache` entry. A failed evaluation publishes no new result, so
an older filtered-result entry remains until a later successful evaluation or
explicit cleanup. The current session-lifecycle callback clears the SNV cache;
filtered-result cleanup is not yet wired because no endpoint consumes that
snapshot yet.

## Derived simple-filter values

Panel and lookup filters compare against `hugo_symbol`; users work with gene
names rather than HGNC identifiers. The current loader must verify how a real
multi-gene annotation is represented before production use.

Until a dedicated depth column is supplied, read depth is derived during filter
evaluation: tumor depth is `t_ref_count + t_alt_count`, normal depth is
`n_ref_count + n_alt_count`. When both depths are known, the smaller depth is
compared with `min_read_depth`. When only one is known, that known depth is
used. When neither can be derived, the variant is retained: missing evidence
must never exclude a variant. The resolver is isolated in `Domain/derived.rs`
so a later native depth annotation can replace it without changing filter
orchestration.

Until a source supplies `impact_severity`, the filter engine derives it from
`sequence_ontology` during evaluation. If a variant has several consequences,
the highest known severity wins. The initial mapping is deliberately isolated
in an impact-severity resolver so a supplied column can replace it without
changing filter evaluation:

| Severity | Sequence Ontology terms |
| --- | --- |
| `HIGH` | `splice_acceptor_variant`, `splice_donor_variant`, `stop_gained`, `stop_lost`, `frameshift_variant`, `start_lost`, `exon_loss_variant`, `transcript_ablation`, `chromosome_number_variation`, `rare_amino_acid_variant` |
| `MED` | `missense_variant`, `inframe_insertion`, `inframe_deletion`, `disruptive_inframe_insertion`, `disruptive_inframe_deletion`, `conservative_inframe_insertion`, `conservative_inframe_deletion`, `regulatory_region_ablation` |
| `LOW` | `initiator_codon_variant`, `splice_region_variant`, `synonymous_variant`, `stop_retained_variant` |
| `MODIFIER` | `coding_sequence_variant`, `intron_variant`, `intergenic_variant`, `downstream_gene_variant`, `upstream_gene_variant`, `5_prime_UTR_variant`, `3_prime_UTR_variant`, `regulatory_region_variant`, `TF_binding_site_variant`, `mature_miRNA_variant`, `nc_transcript_variant`, `NMD_transcript_variant`, `non_coding_exon_variant`, `incomplete_terminal_codon_variant`, `transcript_amplification`, `feature_elongation`, `feature_truncation` |

An active gnomAD filter cannot be evaluated until a supported frequency column
is loaded and therefore returns a user-readable bad-request response. CNV
filter settings are reserved in the contract, but have no evaluation path
until CNV data exists.

## Evaluation order

All active filters are combined with AND in the first release; the contract
must permit a later OR extension. Simple filters reduce index variants first. The result feeds the complex
filter, while parent variants remain available as inheritance evidence and do
not have to pass the simple filters themselves. Implementations should reuse
derived lookup structures and avoid rescanning the complete cache for each
enabled filter.

## SNV matching and absence

Two SNVs match only when chromosome, position, reference allele, and alternate
allele are equal. CNV matching is out of scope.

The data model stores variants, not wild types. Therefore, an absent matching
variant for a selected parent is treated as wild type in the first release.

## Complex MOI filter

The complex filter derives candidate inheritance modes from index zygosity and
the family evidence:

- `DOM` starts from an index heterozygous variant.
- `REC` starts from an index homozygous variant.
- `COMP_HET` requires two distinct heterozygous index variants in the same gene.

LOH is treated as homozygous for this filter. `unk` is ignored as a fallback
case and must not produce a positive MOI match.

Index-only evaluates the index condition. Duo first evaluates the index, then
compares it with one selected parent. Trio compares the evaluated index with
both selected parents. The resulting inheritance states include parental,
single-parental, full-parental, and de-novo cases according to the selected UI
options. Small helpers should centralize zygosity classification, SNV matching,
gene grouping, and inheritance classification so Index-only, Duo, and Trio do
not duplicate genetic rules.

`checkForDenovo` only applies to Duo and Trio. If it is false, a configuration
that requires a de-novo contribution has no match. If it is true, a de-novo
variant may satisfy the relevant configuration; for example, a compound pair
may consist of one inherited and one de-novo heterozygous variant.

`paternalDiseaseKnown` and `maternalDiseaseKnown` denote a known disease
status for the selected parent and therefore require inheritance from that
parent. For a dominant/heterozygous index candidate, the affected parent must
carry the matching SNV as HET and the other parent must not carry it. For a
recessive/homozygous index candidate, the affected parent must be HOM; the
other parent may be HET but must not be HOM. The final truth table must express
the corresponding Duo and Trio cases for every enabled option.

## MOI test matrix

`WT` means no matching SNV. `LOH` normalizes to `HOM`. `UNK` contributes no
positive inheritance evidence and is treated like unavailable evidence for the
following tables. `P` is the selected Duo parent; `F` and `M` are the Trio
father and mother. A row marked `de novo` is accepted only when
`checkForDenovo` is true; a parental row is accepted regardless of that flag.

| Mode | Index requirement | Duo evidence | Classification |
| --- | --- | --- | --- |
| `DOM` | matching SNV is HET | `P=HET` or `P=HOM` | parental |
| `DOM` | matching SNV is HET | `P=WT` | de novo |
| `REC` | matching SNV is HOM | `P=HET` or `P=HOM` | parental contribution |
| `REC` | matching SNV is HOM | `P=WT` | de novo contribution |
| `COMP_HET` | two different HET SNVs in one gene | each component is HET or WT in `P` | inherited, de-novo, or mixed per component |

For Trio, the same component classification is made against each parent:

| Mode | Parent evidence | Classification |
| --- | --- | --- |
| `DOM` | exactly one of `F`, `M` carries matching HET/HOM | parental |
| `DOM` | both are WT | de novo |
| `REC` | both carry at least HET | full parental contribution |
| `REC` | exactly one carries at least HET | de-novo contribution |
| `REC` | both are WT | de novo |
| `COMP_HET` | the two components have sources `F/F`, `F/M`, `M/F`, or `M/M` | fully parental |
| `COMP_HET` | one component has source `F` or `M`, the other has no source | mixed inherited/de novo |
| `COMP_HET` | neither component has a parent source | de novo |

For `COMP_HET`, a parent is a source of a component if that parent has the
same SNV as HET or HOM. Phase is intentionally not checked. Therefore all
source combinations in the table are treated as valid compound-heterozygous
pairs once the relevant option gates pass, and both index variants are kept.

`paternalDiseaseKnown` requires paternal inheritance and
`maternalDiseaseKnown` requires maternal inheritance. For `DOM`, the required
parent must be HET and the other must be WT. For `REC`, the required parent
must be HOM and the other may be HET but not HOM. For `COMP_HET`, each enabled
known-disease parent must supply at least one distinct component; a component
used to meet paternal inheritance must be WT in the mother, and vice versa.
Both known-disease flags are invalid for `DOM` and `REC`, but are valid for
`COMP_HET` only when father and mother each supply a different component.

The first release has no phasing guarantee. A matching pair of distinct
heterozygous variants in the same gene is therefore treated as COMP_HET without a separate
"possible" result category.

## Gene-MOI and Stringent

Gene-MOI knowledge is separate from the zygosity-derived candidate mode. The
initial Gene-MOI checker is deliberately prepared but returns `not_known` for
every gene until a validated data source is connected.

Without Stringent, `not_known` does not remove a candidate. With Stringent,
`not_known` removes it from the beginning. A later implementation replaces the
always-`not_known` checker with genuine gene-MOI knowledge; it must not change
the surrounding filter contract.
