# STORY-005 – Spec: REST-Funktionen allgemein durch Plugins deklarieren

## Was und warum

Implementiert via `PluginManifest` / `PluginEndpointDescriptor` und
`IPlugin::handle_endpoint()`. Plugins deklarieren ihre REST-Endpunkte (Pfad,
Methode, Query-Parameter, Request-/Response-Typen) vollständig im Manifest;
`PluginManager` lädt Manifeste beim Start, `PluginCatalog` validiert
Kollisionen und reservierte Routen, `PluginRouteFactory` erzeugt echte
Rocket-Routen und OpenAPI-Operationen. Alle Rocket-, HTTP-, CORS-, Auth- und
OpenAPI-Anliegen bleiben in `UserApi`; Plugins sind frameworkneutral.

## Schnittstellen / betroffene Dateien

- `UseCases/src/Plugin/ApiContract.rs`: `PluginEndpointDescriptor` (~Zeile
  185), `PluginManifest` (~Zeile 269).
- `UseCases/src/Interfaces/IPlugin.rs` (~Zeile 106) und
  `UseCases/src/Plugin/mod.rs` (~Zeile 454): `handle_endpoint`.
- Konsumenten: `Plugins/VariantFilter/src/lib.rs::handle_endpoint()` und
  `Plugins/VariantFilter/src/Api/mod.rs::manifest()`; ebenso das
  `ProcessTracker`-Beispielplugin.

## Verifikation

Beide Beispiel-Plugins (`ProcessTracker`, `VariantFilter`) deklarieren ihre
gesamten Endpunkte im Manifest und implementieren `handle_endpoint()`. Die
Katalog-, Routen-, OpenAPI- und Integrationstests verifizieren die
dynamische Registrierung, Kollisionserkennung, Request-Validierung,
Response-Härtung und Session-Lifecycle-Callbacks. Die Architektur ist in
`docs/REST_API_ARCHITECTURE_DE.md` (Abschnitte 1-10) vollständig
dokumentiert. Am 2026-09-25 gegen den aktuellen Code bestätigt.
