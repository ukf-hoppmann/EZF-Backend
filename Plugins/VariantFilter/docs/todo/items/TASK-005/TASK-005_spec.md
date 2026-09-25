# TASK-005 – Spec: SNV-Load über die REST-API bereitstellen

## Was und warum

`POST /loadSnvData` validiert eine Liste eindeutiger Patienten-IDs, verwendet
im Login-Modus den gehashten Session-Schlüssel und die verifizierte
Benutzer-ID und liefert Status, Load-ID, Generation, Patienten-/
Analyseauswahl, Variantenzahl, Annotationsnamen, serialisierte Cache-Größe,
End-to-End-Laufzeit und beschreibende Warnungen. Fehlende Analysen sollen ein
`200 OK` mit `status: "not_loaded"` sein; technische Fehler bleiben
Serverfehler.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Api/mod.rs`: Endpunkt-Deklaration in
  `manifest()` über den `PluginManifest`/`PluginEndpointDescriptor`-Vertrag
  (`UseCases::Plugin::ApiContract`), Tag „Genetic data“; Implementierung in
  `call_variant_filter_post_processing()`.

**Siehe `TASK-001`:** Der `not_loaded`-Zweig ist im aktuellen Code nicht
erreichbar (die gebaute Antwort wird verworfen, danach läuft die Funktion in
`publish_loaded` weiter). Bis das behoben ist, erfüllt dieser Endpunkt die
Completion Criteria für den Fehlerfall „fehlende Analyse“ nicht vollständig.

## Verifikation

Sieben API- und OpenAPI-Tests laufen sowohl mit `login_required,swagger` als
auch separat mit `no_login_required,swagger`. Der relevante
Orchestrierungsbereich erreichte in beiden Modi 60 von 60 Zeilen;
Requestvalidierung, atomarer Non-Load, erfolgreiche Publikation, technischer
Abort, Session-Schlüssel, Laufzeit sowie OpenAPI-Pfad, Request-Schema und
Statusantworten sind abgedeckt. Am 2026-09-25 wurde beim erneuten Lesen des
Codes der oben beschriebene Abbruchpfad-Bug gefunden, der von den
bestehenden Tests offenbar nicht getroffen wird (kein Test mit einer
Patientenliste, die eine fehlende Analyse *und* passende `patient_ids`
kombiniert).
