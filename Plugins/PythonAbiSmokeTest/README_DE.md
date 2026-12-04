# PythonAbiSmokeTest – Python über Plugin ABI V2

Dieses Beispiel prüft, ob die bestehende Rust-Plugin-Runtime den ABI-V2-Vertrag für ein Plugin aufrufen kann, dessen fachlicher Endpunkt in Python implementiert ist.

## Architekturhinweis

Die aktuelle EZF-Runtime lädt native Shared Libraries über `InstantiateV2`. Eine gewöhnliche `.py`-Datei exportiert diesen nativen C-ABI-Einstiegspunkt nicht. Deshalb exportiert eine kleine native C++-Brücke `InstantiateV2` und bindet CPython ein. Der Endpunkt, der Pluginname und das Manifest werden durch den eingebetteten Python-Code in `python/plugin_impl.py` bereitgestellt. CMake bettet die Datei beim Bauen in die Shared Library ein; die `.py`-Datei muss zur Laufzeit nicht separat gefunden werden.

## Voraussetzungen

- CMake 3.20+
- C++17-fähiger Compiler
- Python-Entwicklungsdateien passend zur verwendeten Python-Installation (`Python.h` und eine linkbare Python-Library)
- Rust-Toolchain für den Host-Integrationstest

## Bauen

Vom Repository-Root:

```bash
cmake -S Plugins/PythonAbiSmokeTest -B /tmp/ezf-python-abi-build -DCMAKE_BUILD_TYPE=Release
cmake --build /tmp/ezf-python-abi-build --config Release
```

Falls CMake eine andere Python-Installation wählen soll, kann `Python3_ROOT_DIR` beim Konfigurieren gesetzt werden.

## Echter Test über den Rust PluginHost

```bash
EZF_RUN_PYTHON_PLUGIN_ABI_TEST=1 cargo test --manifest-path Plugin-Platform/Cargo.toml -p PluginHost --test python_plugin_abi -- --nocapture
```

Der Test baut die Shared Library, erzeugt eine explizite `PluginHostInstance` und lädt sie mit `host.load_plugin_file(...)`. Anschließend ruft er `GET /python-abi-smoke/ping` durch den echten ABI-V2-Aufrufpfad auf, validiert die JSON-Antwort und entlädt das Plugin.

## Erwartete Antwort

```json
{
  "plugin": "PythonAbiSmokeTest",
  "language": "Python",
  "abi_version": 2,
  "endpoint": "ping",
  "loaded": true,
  "python_version": "3.x.y",
  "message": "Python handler executed through the Rust PluginHost ABI V2 adapter"
}
```

## Grenzen des Beispiels

- Kein Datenbankzugriff; absichtlich nur ein Smoke-Test.
- Der CPython-Interpreter wird mit isolierter Konfiguration initialisiert (keine Übernahme von `PYTHONHOME`, `PYTHONPATH` oder `sitecustomize`) und beim Plugin-Unload nicht finalisiert. So kann ein einzelnes dynamisches Plugin keinen gemeinsam verwendeten Interpreter versehentlich beenden.
- Die GIL serialisiert Python-Ausführung typischerweise; dieses Beispiel prüft die ABI-Kompatibilität, nicht Python-Parallelität oder Performance.
- Das Manifest verwendet absichtlich Contract `11`, obwohl der Host aktuell Contract `12` implementiert und Manifest-Verträge von `8` bis `12` akzeptiert. Damit prüft das Beispiel die Rückwärtskompatibilität des Hosts. Der Ping-Endpunkt ist explizit mit `authenticated_only` markiert: Eine gültige Backend-Session ist erforderlich, eine zusätzliche UMA-Prüfung findet nicht statt. Die Vertragsversion wird in `CONTRACT_VERSION` zentral für das eingebettete Python-Manifest festgelegt.
