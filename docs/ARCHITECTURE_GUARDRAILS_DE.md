# Architekturregeln und Regressionstests

Dieses Dokument hält die Abhängigkeitsregeln fest, die für die EZF-Backend-Architektur gelten. Die Regeln werden durch `BackendSrv/tests/architecture_boundaries.rs` gegen die Cargo-Manifeste geprüft.

## Verbindliche Abhängigkeitsrichtungen

| Komponente | Darf abhängen von | Darf nicht abhängen von |
|---|---|---|
| `BackendSrv` | `UserApi`, `Infrastructure`, `UseCases`, `PluginHost`, `ApplicationConfig` | konkreten Domain- oder DataSource-Plugins |
| `UserApi` | `PluginHost`, Plugin-/Runtime-Verträgen, `UseCases`, `ApplicationConfig` | `BackendSrv`, `Infrastructure` zur Laufzeit sowie konkreten Plugin-Implementierungen |
| `Infrastructure` | `PluginHost`, SDK-/Database-Contracts, explizite Anwendungs-Integrationsverträge wie `ProcessDatasetContracts`, `UseCases`, `ApplicationConfig` | konkreten Domain- oder DataSource-Plugins |
| `UseCases` | fachlich neutrale Anwendungs- und Serialisierungsbibliotheken | API-, Infrastruktur-, Host- oder Plugin-Implementierungen |
| Domain-Plugins | `PluginContracts`, `DatabaseContracts`, `FilterContracts`, explizit zugeordnete Anwendungsverträge wie `ProcessDatasetContracts` und allgemeine Bibliotheken | Backend-Kern, `UserApi`, `Infrastructure`, `UseCases` und konkrete DataSource-Plugins |
| DataSource-Plugins | `DatabaseContracts`, `PluginContracts` und konkrete Treiber-/ORM-Bibliotheken | Backend-Kern, `PluginHost`, Domain-Plugins und andere Plugin-Implementierungen |
| Plugin-Platform | SDK-Verträge und technische Runtime-Bibliotheken | Backend-Schichten und konkrete EZF-Domain-Plugins |

`BackendSrv` ist der Composition Root. Die Verknüpfung zu Plugin-Implementierungen erfolgt zur Laufzeit über den Plugin-Katalog und nicht über statische Cargo-Abhängigkeiten.

`ProcessDatasetContracts` ist ein fachlicher Integrationsvertrag des Backend-Anwendungsworkspaces. Er darf von `Infrastructure` und dem konkreten Provider dieser Fähigkeit verwendet werden, gehört aber weder zu `Plugin-Platform` noch zum generischen `Plugin-SDK`. Das Plugin-SDK darf generische Endpoint-Descriptoren und die Validierung host-reservierter Routen definieren, aber keine anwendungseigenen API-Pfade, konkreten Plugin-Endpoint-Kennungen oder Dataset-Transfer-Semantik enthalten.

## Workspace-Regeln

- `ApplicationConfig` ist ein explizites Mitglied des Root-Cargo-Workspaces.
- `Plugin-Platform` und das verschachtelte `Plugin-SDK` behalten ihre eigenen Cargo-Workspaces.
- `Common`, `Entities`, `Plugins/Panels` und `Plugins/Database/Onkostar` sind historische, nicht mehr aktive Crate-Strukturen. Ihre leeren bzw. verwaisten Cargo-Manifeste werden nicht weitergeführt.
- Die vendorten `welds`-Crates bleiben im Root-Workspace, weil sie vom aktiven `MolgenDB`-Plugin und von Infrastructure-Tests verwendet werden.
- `odbc-rs` bleibt vorerst als eigenständiger historischer Vendor-Baum erhalten, ist aber kein Mitglied des aktiven Root-Workspaces und wird von keinem aktiven Crate als Dependency verwendet.

## Tests ausführen

Gezielte Architekturprüfung:

```bash
cargo test -p BackendSrv --test architecture_boundaries
```

Alle Tests des Root-Workspaces einschließlich der Architekturprüfung:

```bash
cargo test --workspace
```

Die Prüfung wertet die normalen Cargo-Abhängigkeiten aus. Test-only-Abhängigkeiten werden bei den Laufzeit-Schichtungsregeln bewusst getrennt betrachtet, damit beispielsweise eine Integrationstest-Abhängigkeit keine produktive Abhängigkeitsrichtung vortäuscht.
