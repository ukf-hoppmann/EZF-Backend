# C++23 Plugin-ABI-Smoke-Test

Dieses Beispiel ist ein eigenständiges C++23-Shared-Library-Plugin für den EZF-PluginHost. Es verwendet **Plugin ABI V2** (`InstantiateV2`) und benötigt keine Rust- oder JSON-Bibliothek auf C++-Seite.

Es registriert genau einen Testendpunkt:

```http
GET /cpp23-abi-smoke/ping
```

Erwarteter JSON-Body:

```json
{
  "plugin": "Cpp23AbiSmokeTest",
  "language": "C++23",
  "abi_version": 2,
  "endpoint": "ping",
  "loaded": true,
  "message": "C++ plugin crossed Rust PluginHost ABI successfully"
}
```

## 1. Plugin kompilieren

Benötigt werden CMake 3.20+ und ein C++23-fähiger Compiler (z. B. aktuelles Clang oder GCC).

```bash
cmake -S Plugins/Cpp23AbiSmokeTest -B /tmp/ezf-cpp23-abi-build -DCMAKE_BUILD_TYPE=Release
cmake --build /tmp/ezf-cpp23-abi-build --config Release
```

Die erzeugte Bibliothek heißt plattformabhängig:

- Linux: `libCpp23AbiSmokeTest.so`
- macOS: `libCpp23AbiSmokeTest.dylib`
- Windows: `Cpp23AbiSmokeTest.dll`

## 2. Gegen den echten Rust-PluginHost testen

Am einfachsten ist der dedizierte Rust-Integrationstest. Er kompiliert das C++-Plugin mit CMake, erzeugt eine explizite `PluginHostInstance`, lädt die Shared Library mit `host.load_plugin_file(...)`, ruft den Endpoint über die echte Rust-ABI auf, kontrolliert die JSON-Antwort und entlädt das Plugin wieder.

```bash
EZF_RUN_CPP23_PLUGIN_ABI_TEST=1 cargo test --manifest-path Plugin-Platform/Cargo.toml -p PluginHost --test cpp23_plugin_abi -- --nocapture
```

Ohne `EZF_RUN_CPP23_PLUGIN_ABI_TEST=1` überspringt dieser Zusatztest den C++-Build, damit die normalen Rust-Tests keine CMake-/C++-Abhängigkeit bekommen.

## 3. Über HTTP testen

1. Plugin kompilieren.
2. Die Shared Library in das aktive Plugin-Verzeichnis legen. Standardmäßig verwendet das Backend `${EZFBACKEND_HOME}/deployment/debug/plugins` für Debug-Builds bzw. `${EZFBACKEND_HOME}/deployment/release/plugins` für Release-Builds.
3. Backend neu starten und im Log bestätigen, dass `Cpp23AbiSmokeTest` geladen wurde. Beim ersten Versuch empfiehlt sich ein separates Test-Plugin-Verzeichnis, damit nicht versehentlich ein zweites Plugin mit demselben Endpunkt geladen wird.
4. Den Endpunkt mit einer gültigen Backend-Session aufrufen, z. B. im angemeldeten Browser oder per `curl` mit dem Session-Cookie der eigenen Testumgebung:

```bash
curl --fail-with-body \
  -H "Cookie: <SESSION_COOKIE_NAME>=<SESSION_COOKIE_VALUE>" \
  http://127.0.0.1:8000/cpp23-abi-smoke/ping
```

Port und Cookie-Namen an die lokale Backend-Konfiguration anpassen. Der HTTP-Aufruf durchläuft zusätzlich die dynamische API-Routenauflösung und die Authentifizierung. Der Rust-Integrationstest prüft gezielt die Plugin-ABI, unabhängig von HTTP-Authentifizierung. Die Assertion gibt im Fehlerfall außerdem den tatsächlich empfangenen Response-Body aus, damit Abweichungen direkt sichtbar sind.

## ABI-Hinweise

- Der exportierte Einstiegspunkt heißt exakt `InstantiateV2`.
- Das Beispiel spiegelt die C-kompatiblen Strukturen aus `PluginAbi/src/lib.rs` nach. **Es gehen keine `std::string`, STL-Container, Exceptions oder C++-Objekte über die ABI-Grenze.**
- Der PluginHost besitzt die Ausführung und den Lebenszyklus. Die Bibliothek stellt eine C-kompatible VTable bereit und gibt ihre Antwortpuffer über `free_buffer` selbst frei.
- Die optionale ABI-V2-Raw-Response-Erweiterung ist aktiviert. Damit prüft das Beispiel den aktuellen, effizienten `handle_endpoint_raw`-Pfad mit getrennten Metadaten- und Body-Puffern; der ursprüngliche `handle_endpoint`-Callback bleibt als Kompatibilitätsfallback implementiert.
- `kPluginContractVersion` und `contract_version` müssen innerhalb des SmokeTest-Plugins übereinstimmen. Das Manifest verwendet absichtlich Contract `11`, obwohl der Host aktuell Contract `12` implementiert und Manifest-Verträge von `8` bis `12` akzeptiert. Damit prüft das Beispiel die Rückwärtskompatibilität des Hosts. Der Ping-Endpunkt ist explizit mit `authenticated_only` markiert: Eine gültige Backend-Session ist erforderlich, eine zusätzliche UMA-Prüfung findet nicht statt.
- Dieses Beispiel bietet absichtlich keine Datenbankfunktion an. Der Endpoint dient nur zum Nachweis des Load-, Manifest-, Request-, Response- und Unload-Pfads.
