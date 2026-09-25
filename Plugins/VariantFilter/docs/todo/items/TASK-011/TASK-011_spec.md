# TASK-011 – Spec: Minimalen Plugin-zu-REST-Integrationsweg bereitstellen

## Was und warum

Verglichen wurden feste VariantFilter-Endpunkte, ein generischer Plugin-Dispatcher
und eine Startzeit-Registrierung. Gewählt wurde ein fester fachlicher REST-Weg mit
internen typisierten Verträgen und Delegation über den bestehenden Plugin-Manager:
`UserApi` orchestriert `begin → MolgenDB read → publish/abort` außerhalb des
globalen Plugin-Locks, damit kein verschachtelter synchroner Plugin-Aufruf
entsteht. Nur die feste Route ist öffentlich, interne VariantFilter-Operationen
bleiben ausschließlich über den Plugin-Manager erreichbar.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Api/mod.rs`: `manifest()` deklariert die Endpunkte
  typisiert (`get`/`post` Builder aus `UseCases::Plugin::ApiContract`);
  `handle()` dispatcht nach `endpoint_id`.
- `Plugins/VariantFilter/src/lib.rs::handle_endpoint()` delegiert an
  `Api::handle(self, request)`.
- `call_variant_filter()` → `plugin.buildProtocol()` → `domainSetup()` →
  `getDomain().apply()` realisiert das Begin/Publish/Abort-Muster;
  `call_variant_filter_post_processing()` (`Plugins/VariantFilter/src/Api/mod.rs`)
  bricht bei fehlender Auswahl oder Mismatch ab und veröffentlicht sonst.
- Genereller Deklarationsmechanismus (`PluginManifest`, `PluginEndpointDescriptor`,
  `IPlugin::handle_endpoint`) liegt im `UseCases`-Crate, siehe `STORY-005`.

## Verifikation

Dynamisches Plugin, Login- und No-Login-API wurden im vollständigen
Standardprofil gemeinsam geprüft. Die verifizierte Session- und
Benutzeridentität wird an Begin, Publish und Abort weitergereicht; die
Cache-Bereinigung verwendet ausschließlich den nicht rückrechenbaren
Session-Schlüssel. Am 2026-09-25 gegen den aktuellen Code erneut bestätigt
(`Plugins/VariantFilter/src/Api/mod.rs`, `Plugins/VariantFilter/src/lib.rs`).
Dabei wurde in `call_variant_filter_post_processing()` ein separater Bug im
Abbruchpfad bei fehlender Analyse gefunden, der `TASK-001`/`STORY-001`
betrifft, nicht diesen Integrationsweg selbst (siehe `TASK-001` Notes).
