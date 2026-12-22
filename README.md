# GitKraft

Cliente gráfico de Git para escritorio con Tauri 2, Rust, Vue 3 y TypeScript.

La primera versión verifica la instalación de Git y permite elegir una carpeta con el selector nativo. Solo muestra su nombre. La lectura de ramas, cambios e historial está prevista para H1.

## Empezar

Instala los [requisitos de desarrollo](.github/docs/ingenieria/entorno.md) y ejecuta en la raíz del proyecto

```sh
npm ci
npm run desktop
```

Usa Cmd + O en macOS o Ctrl + O en Windows y Linux para elegir una carpeta. La barra inferior indica qué versión de Git se ha detectado. El tema sigue al sistema hasta que elijas otro en la ventana.

| Comando | Función |
| --- | --- |
| `npm run check` | Verificar formato, tipos, pruebas, rustfmt y Clippy |
| `npm run dev` | Previsualizar Vue en el navegador con una selección simulada |
| `npm run bundle -- --bundles app` | Generar la aplicación local en macOS |

Consulta el [plan de entregas](.github/docs/producto/hitos.md), la [arquitectura](.github/docs/arquitectura/estructura.md) y la [guía para colaborar](AGENTS.md).
