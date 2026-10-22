# Dynamic SNV raw-data model

The VariantFilter plugin owns the internal SNV model in
`Plugins/VariantFilter`. It represents one complete load as two related
structures:

- `SnvRawData` is the authoritative, database-aligned record set.
- `VariantMap` is a derived filter index containing stable record IDs only.

`SnvDataset::try_from_raw_data` validates the records before building the
index. It returns the complete pair or an error, so callers cannot obtain a
partially built dataset. The `VariantFilter` application layer publishes the
complete dataset atomically through `SnvCacheStore`; the current implementation
is an in-memory store scoped by an opaque session key.

This model does not change MolgenDB. It adds no migration, table, column,
constraint, index, or DDL operation.

## Database alignment

Every record keeps its explicit database primary key. Foreign keys and
timestamps needed to trace a value back to its source record are fields on the
record and are not inferred solely from a collection key.

| MolgenDB table | Rust record | Collection key |
|---|---|---|
| `patients` | `PatientRecord` | `Uuid` |
| `samples` | `SampleRecord` | `Uuid` |
| `sequences` | `SequenceRecord` | `Uuid` |
| `seq_ana_maps` | `SeqAnaMapRecord` | `SeqAnaMapKey` |
| `analyses` | `AnalysisRecord` | `Uuid` |
| `variants` | `VariantRecord` | `Uuid` |
| `simple_variants` | `SimpleVariantRecord` | `Uuid` |
| `analysis_specific_variants` | `AnalysisSpecificVariantRecord` | `Uuid` |
| `annotations` | `AnnotationRecord` | `Uuid` |
| `annotation_maps` | `AnnotationMapRecord` | `AnnotationMapKey` |

Tables with UUID primary keys use `HashMap<Uuid, Record>`. Join tables use
typed composite keys matching their database primary keys. `Vec` is reserved
for relationships where multiple values are expected, such as several
annotation values with the same name or several occurrences in one filter
bucket.

`SimpleVariantRecord` includes the alleles, allele hashes, chromosome,
positions, variant type, timestamps, its own ID, and `variant_id`.
`AnalysisSpecificVariantRecord` is the occurrence boundary and retains its own
ID together with `variant_id`, `analysis_id`, and `tool_id`. Consequently,
occurrences from different analyses or callers remain distinct.

## Identity and relationship validation

`SnvRawData::validate` fails before index construction when:

- a UUID map key differs from the record's primary key;
- a composite map key differs from the foreign keys stored in its record;
- a required patient, sample, sequence, analysis, variant, occurrence, or
  annotation reference is missing;
- an occurrence cannot be resolved to exactly one `simple_variants` record.

Variant-map construction additionally requires every occurrence's analysis to
resolve to at least one patient through
`seq_ana_maps → sequences → samples`. Errors name the broken database
relationship and preserve the involved IDs for diagnosis.

## Dynamic annotations

All annotations are loaded by name. The model does not define a closed list of
allowed annotations:

```text
HashMap<String, Vec<AnnotationValue>>
```

Each `AnnotationValue` stores:

- `annotation_id`;
- the exact `raw_value` read from the database;
- the selected interpretation kind;
- an optional typed interpretation.

Failed interpretation never discards or rewrites the raw value. Unknown names
remain strings. Multiple records with the same annotation name remain separate
values in the vector.

The explicit mapping is versioned by
`ANNOTATION_TYPE_MAPPING_VERSION`. Version 1 contains:

| Annotation name | Interpretation |
|---|---|
| `zygosity` | `Zygosity` (`het`, `hom`, `loh`, `unk`) |
| `t_ref_count`, `t_alt_count` | Integer |
| `n_ref_count`, `n_alt_count` | Integer |
| `is_tumorsuppressor`, `is_oncogene`, `is_hotspot` | Boolean |
| `is_flag`, `is_gene_positive_list` | Boolean |
| every other name | String |

Boolean interpretation accepts `true`, `false`, `1`, and `0`
case-insensitively after trimming. Integer and zygosity interpretation also use
a trimmed view. The stored raw value is always byte-for-byte the original Rust
string.

The filter does not derive a candidate mode of inheritance from a database MOI
annotation. It derives `DOM`, `REC`, and `COMP_HET` from zygosity and the
selected family constellation. A separate, prepared Gene-MOI checker currently
returns `not_known` for every gene until a validated source is available.
Non-stringent filtering keeps `not_known` candidates, while Stringent removes
them. The implemented first-release filter contract, including the later
replacement of the placeholder checker, is documented in
`docs/guides/variant-filter-contract.md`.

## Derived variant map

The filter index has the shape:

```text
variant_id → patient_id → [analysis_specific_variant_id]
```

It contains no copied patient, variant, analysis, tool, or annotation records.
Every occurrence ID resolves against
`SnvRawData::analysis_specific_variants`, which in turn retains the source
analysis, tool, and variant IDs. This avoids record duplication for large
loads while keeping the index rebuildable from the authoritative raw records.

Occurrence vectors are sorted and deduplicated during construction. One
analysis may resolve to multiple patients through its sequences, and one
variant may retain occurrences from multiple analyses and callers.

## Serialization and cache sizing

All records, composite keys, raw data, and the variant map support Serde
round-trips. Composite keys use the JSON object-key form
`<first-uuid>:<second-uuid>`.

`SnvDataset::serialized_footprint` reports the serialized byte size of
`raw_data`, `variant_map`, and their combined dataset. This measures the cache
payload representation; it is not an estimate of allocator or process-memory
overhead.

The first cache implementation does not enforce a maximum size or expiration
timeout. One successfully published dataset remains current until the session
is cleared or a newer successful load replaces it. Failed, aborted,
`not_loaded`, or stale attempts do not replace the current dataset.

The standard Harness Rust runner executes `cargo llvm-cov`, exports JUnit and
Cobertura evidence, and enforces at least 85 percent line coverage for
`Plugins/VariantFilter/src`.

## Follow-up boundaries

- MolgenDB loads these records through a read-only, parameterized reader without
  schema changes.
- Shared load contracts live in `Entities`; the typed raw-data model and cache
  remain owned by `VariantFilter`.
- `SnvCacheStore` keeps persistence replaceable. A future persistent
  implementation can store session metadata, generation and load rows, and the
  serialized dataset, then publish the new active generation in one transaction
  with an attempt check. No persistent cache is part of version 1.
- Version 1 loads SNVs only. CNVs, fusions, and explicit multi-analysis loads
  remain separate follow-up work.
