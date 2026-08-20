# Panels-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`Panels` ist ein kleines Domain-Plugin für EZF-Backend. Im aktuellen Quellstand definiert es keine panelspezifischen Fachfunktionen. Stattdessen übernimmt es ein bereits erzeugtes `Protocol`, lässt über `Infrastructure::BuildOperationHandler` die passende Operation erzeugen und delegiert `IDomain::apply()` an diese Operation.

## Status

| Eigenschaft                          | Wert          |
| ------------------------------------ | ------------- |
| Cargo-Paket                          | `Panels`      |
| Paketversion                         | `0.1.0`       |
| Plugin-Art                           | Domain-Plugin |
| Bibliothekstyp                       | Rust-`cdylib` |
| Laufzeitname                         | `Panels`      |
| Plugin-spezifische Konfiguration     | keine         |
| Aktuelles `function_modules`-Mapping | keines        |
| Staging durch `make.sh`              | ja            |

Das plattformspezifische Artefakt heißt normalerweise `libPanels.so` unter Linux, `libPanels.dylib` unter macOS oder `Panels.dll` unter Windows.

## Zuständigkeiten

```mermaid
flowchart LR
    Caller[Aufrufer mit vorhandenem Protocol]
    Plugin[Panels-Plugin]
    Builder[Infrastructure::BuildOperationHandler]
    Operation[IOperation]
    Response[IResponse]

    Caller -->|domainSetup(path, protocol)| Plugin
    Plugin --> Builder
    Builder --> Operation
    Caller -->|apply(user)| Plugin
    Plugin --> Operation
    Operation --> Response
```

Die Implementierung bietet:

- Lifecycle-Verarbeitung über `on_load()` und `on_unload()`;
- dynamisches Downcasting über `IDynamic`;
- Klonen der aktuellen Operation über `IOperation::to_op_box()`;
- Protocol-zu-Operation-Setup über `BuildOperationHandler`;
- Response-Delegation über `IDomain::apply()`.

`CreatePlugin()` ruft `prepareStartup()` auf und exportiert über `declare_plugin!` das erforderliche Symbol `Instantiate`.

## Aktivierung und Routing

`Panels` wird gebaut und gestaged, aber keine der eingecheckten Hauptkonfigurationen ordnet dem Plugin eine Funktion zu. Das entspricht dem aktuellen Projektstand.

Der generische Plugin-Dispatch ruft vor `domainSetup()` die Methode `IPlugin::buildProtocol(function, params)` auf. `Panels` überschreibt `buildProtocol` **nicht**; die Default-Implementierung des Traits ist `unimplemented!()`. Ein neuer `function_modules`-Eintrag für `Panels` würde deshalb ohne vorherige Implementierung einer Protocol-Factory zur Laufzeit panicen.

Für eine reguläre Einbindung in den REST-/Domain-Pfad sind erforderlich:

1. unterstützte Funktionen und Parsing-Regeln definieren;
2. `buildProtocol()` für `Panels` implementieren;
3. Funktionsnamen in der ausgewählten Hauptkonfiguration auf `Panels` mappen;
4. Request-/Response-Tests für jede neue Funktion ergänzen;
5. Laden und Ausführung in Debug- und Release-Staging prüfen.

## Build und Staging

Nur dieses Plugin bauen:

```bash
cargo build -p Panels
cargo build -p Panels --release
```

Das Staging-Skript erwartet die Bibliothek unter:

```text
target/debug/libPanels.<ext>
target/release/libPanels.<ext>
```

und verschiebt sie nach:

```text
deployment/debug/plugins/libPanels.<ext>
deployment/release/plugins/libPanels.<ext>
```

Der Host durchsucht das ausgewählte Plugin-Verzeichnis nach Plattformbibliotheken und löst das exportierte Symbol `Instantiate` auf.

## Tests

Im hochgeladenen Quellstand existiert kein eigenes `Panels`-Testmodul. Mindestens ergänzt werden sollten Tests für:

- Lifecycle-Übergänge;
- Klonen der Operation;
- Verhalten vor `domainSetup()`;
- jedes zukünftige `buildProtocol()`-Mapping;
- Laden der kompilierten dynamischen Bibliothek über den `PluginManager`.

Workspace-Prüfungen bleiben sinnvoll:

```bash
cargo test -p Panels
cargo check -p Panels --all-targets
```

## Bekannte Einschränkungen und Sicherheitshinweise

- `apply()` liefert nur einen generischen Fehler, wenn keine Operation konfiguriert wurde.
- `Send` und `Sync` werden manuell mit `unsafe` implementiert; das Plugin selbst besitzt keinen internen Synchronisationsmechanismus, der diese Zusicherung begründet.
- Rust-Trait-Objekte über eine Dynamic-Library-Grenze besitzen keine stabile compilerunabhängige ABI. Host und Plugin müssen mit derselben Toolchain und demselben Dependency-Graph gebaut werden.
- Der aktuelle `PluginManager` speichert nur das boxed Plugin-Objekt, nicht den `libloading::Library`-Handle. Dadurch kann die Bibliothek entladen werden, obwohl noch Trait-Objekt-Code referenziert wird. Vor produktiver Nutzung muss die Library mindestens so lange leben wie das Plugin.

## Quellstruktur

```text
Plugins/Panels/
├── Cargo.toml
├── build.rs
└── src/
    └── lib.rs
```

## Weiterführende Dokumentation

- [EZF-Backend-Plugin-System](../../README_DE.md#plugin-system)
- [ProcessTracker-Plugin](../ProcessTracker/README_DE.md)
- [VariantFilter-Plugin](../VariantFilter/README_DE.md)
