# Nexo

Gestor de contraseñas **Open Source**, ultrarrápido, de bajísimo consumo de RAM y **100% P2P (sin VPS ni hosting)** para PC (Windows/Linux/macOS) y móvil (Android/iOS).

## Arquitectura y Stack

* **Core en Rust** (sin Garbage Collector, limpieza automática de secretos en RAM con `zeroize`):
  * `crates/nexo-crypto`: Derivación de clave maestra con **Argon2id** y cifrado autenticado **XChaCha20-Poly1305**.
  * `crates/nexo-core`: Motor **CRDT (`Loro`)** por campo (fusión offline sin conflictos ni pérdida de datos) persistido de forma atómica en **SQLite WAL** (`synchronous = FULL`, `secure_delete = ON`).
  * `crates/nexo-sync`: Transporte P2P directo sobre **QUIC (`iroh`)** con emparejamiento por código QR / ticket (`nx1:...`) y doble cifrado (TLS 1.3 + `VaultKey`). Solo viajan deltas cifrados.
* **Interfaz ultraligera:** **Tauri v2 + Svelte 5 (TypeScript)** usando el WebView nativo del sistema operativo.

## Compilación sin sobrecargar tu PC

* **En la nube (GitHub Actions):** Cada `push` a `main` ejecuta los tests y compila el instalador de Windows (`.exe` / `.msi`) en los servidores gratuitos de GitHub. Puedes descargarlo desde la pestaña **Actions → Artifacts**.
* **En local:** El archivo `.cargo/config.toml` limita la compilación a `jobs = 2` para que tu procesador nunca se sature.

## Comandos rápidos

```bash
# Instalar dependencias del frontend
npm install

# Ejecutar tests del núcleo (criptografía + fusión CRDT offline + P2P QUIC)
cargo test -p nexo-crypto -p nexo-core -p nexo-sync

# Correr app en Windows (modo desarrollo)
npm run tauri dev

# Compilar binario optimizado de producción
npm run tauri build

# Inicializar y correr en Android
npm run tauri android init
npm run tauri android dev
```

## Licencia

Dual-licensed bajo **MIT** o **Apache-2.0**.
