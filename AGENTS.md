---
description: Reglas obligatorias de flujo de trabajo, vista previa y publicación para Nexo
---

# Reglas del Proyecto Nexo

## 1. Desplegar para visualizar y confirmar ANTES de pushear a `main`
- **Nunca hagas `git push origin main` ni publiques un release sin antes desplegar/mostrar una vista previa visual y recibir confirmación explícita del usuario.**
- Antes de integrar cambios de interfaz o funcionalidad en `main`:
  1. Despliega la vista previa (por ejemplo en una rama de preview / entorno web desplegable o vista previa visual aprobada por el usuario) para que el usuario pueda ver y probar los cambios en vivo.
  2. Espera la confirmación explícita del usuario de que el resultado visual y funcional es el esperado.
  3. Solo tras su confirmación, integra y sube a `main`.

## 2. Compilación remota en GitHub (sin saturar la PC local)
- No ejecutes compilaciones pesadas locales (`cargo build`, `cargo test`, `npm run tauri build`, builds de Android) en la computadora del usuario para no consumir CPU/RAM.
- Toda compilación de binarios nativos (Windows `.exe` y Android `.apk`) debe ejecutarse en **GitHub Actions**.

## 3. Versionado y publicación de Releases
- Un `push` a `main` solo sube **Artifacts** en GitHub Actions; **no** actualiza la página de **Releases** ni dispara el aviso de actualización en apps ya instaladas.
- Cuando el usuario confirme los cambios y apruebe publicar una nueva versión:
  1. Incrementa la versión en sincronía en:
     - `package.json`
     - `Cargo.toml` (`[workspace.package]`)
     - `src-tauri/tauri.conf.json`
     - `src/lib/updater.svelte.ts` (`CURRENT_VERSION`)
  2. Haz push a `main` y crea/sube el tag `vX.Y.Z` para que el job `Publish GitHub Release` publique el nuevo instalador `.exe` y `.apk` y las instalaciones existentes detecten la actualización.

## 4. Identidad visual de Nexo
- La paleta base predeterminada de la aplicación debe respetar siempre los colores del logo oficial (`public/nexo-logo.svg`): grafito obsidiana (`#30333A` → `#16171B`), bordes titanio (`#7A7D84`), pilares platino (`#FFFFFF` / `#E4E5EA`) y rayo oro solar (`#FFE873` / `#F7C325`).
