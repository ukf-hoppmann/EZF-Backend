# Session-scoped SNV load API

## Endpoint

`POST <baseUrlExtension>/loadSnvData` starts one atomic SNV load for the
current session. In the supplied configuration the full path is
`/ezfBackend/loadSnvData`.

With the `swagger` feature enabled, the endpoint is listed under
`Genetic data` in `/ezfBackend/docs`. Its generated OpenAPI operation includes
the JSON request body, the successful SNV response schema, and the possible
HTTP error responses. Swagger UI can submit the request through “Try it out”;
login mode still requires the normal authenticated session cookie.

The request contains one or more unique patient IDs:

```json
{
  "patient_ids": [
    "11111111-1111-1111-1111-111111111111",
    "22222222-2222-2222-2222-222222222222"
  ]
}
```

An empty list or duplicate patient ID returns `400 Bad Request`. Invalid or
missing authentication returns the existing authentication response. Database,
plugin, model-validation, and cache-publication failures return a technical
server error and preserve their cause at the internal boundary.

The request remains open until the database read and cache publication have
finished. Version 1 has no load timeout or patient, variant, or byte-size limit.

## Temporary analysis selection

The UI currently knows patients but not analyses. For each patient, the reader
therefore resolves all linked analyses and chooses `analyses[0]`, where
“first” means the first row after the explicit technical ordering
`ORDER BY analyses.id`.

This order is deterministic but has no clinical meaning. Every successful load
returns one warning per patient so the workaround remains visible:

```json
{
  "code": "TEMPORARY_ANALYSIS_AUTO_SELECTION",
  "patient_id": "11111111-1111-1111-1111-111111111111",
  "analysis_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
  "message": "Für Patient 11111111-1111-1111-1111-111111111111 wurde vorübergehend automatisch analyses[0] mit der Analyse-ID aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa ausgewählt, weil die UI noch keine Analyseauswahl übermittelt."
}
```

A later UI and API revision will send an explicit patient/analysis combination.
The current API publishes exactly one selected analysis per patient. The raw
model can retain several analyses, so this does not prevent a later extension.

## Successful response

The endpoint returns `200 OK` with `status: "loaded"` after the complete
dataset and its derived variant map have been validated and atomically
published:

```json
{
  "status": "loaded",
  "load_id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
  "generation": 2,
  "patients": [
    {
      "patient_id": "11111111-1111-1111-1111-111111111111",
      "analysis_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
    }
  ],
  "variant_count": 42,
  "annotation_names": ["is_hotspot", "zygosity"],
  "cache_size_bytes": 123456,
  "duration_ms": 834,
  "warnings": [
    {
      "code": "TEMPORARY_ANALYSIS_AUTO_SELECTION",
      "patient_id": "11111111-1111-1111-1111-111111111111",
      "analysis_id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
      "message": "Für Patient 11111111-1111-1111-1111-111111111111 wurde vorübergehend automatisch analyses[0] mit der Analyse-ID aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa ausgewählt, weil die UI noch keine Analyseauswahl übermittelt."
    }
  ]
}
```

`cache_size_bytes` is the serialized size of authoritative raw data plus the
derived variant map. It is not the allocator or total process-memory usage.
`duration_ms` measures the complete API orchestration from starting the load
until the response is ready, including database read, validation, and cache
publication.

## Temporary cache inspection endpoint

For Swagger-based integration testing, the current session cache can be read
with `GET <baseUrlExtension>/getSnvCache`. The endpoint does not access the
database and does not filter or transform the data. It returns the validated
`raw_data` and the derived `variant_map` from the same published generation,
together with its `load_id`, generation, patient IDs, and creation timestamp.

In login mode the endpoint uses the authenticated session. In no-login mode it
uses the development system-user cache. If the current session has no
published dataset, it returns `404 Not Found`. This endpoint is temporary and
is intended to be removed once the cache has been verified independently of
the future filtered-data API.

## Missing analysis is a non-load result

If at least one requested patient has no linked analysis, the complete
multi-patient attempt is aborted. No partial dataset is published and an
existing cache remains unchanged. This is a descriptive domain outcome, not a
technical failure, so the endpoint returns `200 OK`:

```json
{
  "status": "not_loaded",
  "load_id": null,
  "generation": null,
  "patients": [],
  "variant_count": 0,
  "annotation_names": [],
  "cache_size_bytes": null,
  "duration_ms": 17,
  "warnings": [
    {
      "code": "NO_ANALYSIS_FOUND",
      "patient_id": "22222222-2222-2222-2222-222222222222",
      "analysis_id": null,
      "message": "Für Patient 22222222-2222-2222-2222-222222222222 wurde keine Analyse gefunden. Der gesamte Load wurde nicht ausgeführt; der bisherige Cache bleibt unverändert."
    }
  ]
}
```

Only patients without an analysis receive this warning. Because the complete
request is atomic, patients with a resolved analysis are not returned as a
published selection in a `not_loaded` response.

## Sessions, generations, and reset

The cache key is derived from the authenticated session token and does not
store the raw token. A session owns at most one published SNV dataset.

A generation is the session-local, monotonically increasing number of
successful publications:

- the first successful publication has generation `1`;
- each newer successful publication increments the generation and replaces the
  previous dataset atomically;
- failed, aborted, stale, and `not_loaded` attempts do not increment it;
- clearing a session removes its dataset and counter, so a later successful
  load starts again at generation `1`;
- `load_id` is a separate UUID identifying one load attempt.

The current in-memory dataset remains valid until the session is discarded or
a newer successful load is published. Login-mode logout, explicit token
removal, and expired-session cleanup trigger the generic
`IPlugin::on_session_closed()` lifecycle callback. `UserApi` sends only the
opaque session digest, and `VariantFilter` clears the matching dataset and
generation state inside the plugin. In `no_login_required` mode, the configured
system user uses one deterministic process-local cache key.

The cache currently has no maximum size and no persistent backing store. The
`SnvCacheStore` interface allows a persistent implementation later. A suitable
design would keep session state and its active generation in one table, store
load metadata and serialized datasets by load ID, and switch the active
generation transactionally only if the load attempt is still current. TTL,
size limits, cleanup, and storage format would need explicit operational
decisions before introducing that implementation.

## Scope

Version 1 loads SNVs and dynamic annotations only. CNVs, fusions, additional
variant classes, explicit analysis selection, and several analyses per patient
are intentionally outside this endpoint's current contract.
