# Entorno de desarrollo

[Guía principal](../../agents-instructions.md) · [Convenciones](convenciones.md) · [Hito inicial](../producto/hitos.md)

## Requisitos

- Node.js 22.12 o posterior de la rama 22, o una versión LTS desde la 24. Usar npm y conservar `package-lock.json`.
- Rust estable con Cargo, rustfmt y Clippy. Si se usa rustup, instalar los componentes con `rustup component add rustfmt clippy`. Conservar `src-tauri/Cargo.lock`.
- Los [prerrequisitos nativos de Tauri 2](https://v2.tauri.app/start/prerequisites/) de la plataforma. En macOS se necesitan las herramientas de línea de comandos de Xcode. Para Windows revisar C++, MSVC y WebView2. Para Linux revisar WebKitGTK y las bibliotecas de la distribución.
- Git instalado en una de las [ubicaciones de detección](../decisiones/0001-motor-git.md) para obtener un diagnóstico positivo. El resto de la pantalla funciona aunque no se encuentre Git.

## Instalación y ejecución

Desde la raíz de una copia limpia ejecutar

```sh
npm ci
npm run desktop
```

La CLI local de Tauri arranca Vite en `http://localhost:1420` y compila Rust. La primera ejecución puede tardar mientras Cargo obtiene y compila las dependencias. Evitar arrancar Vite por separado en el mismo puerto. Detener el proceso de desarrollo con Ctrl + C.

Para trabajar únicamente en el navegador, ejecutar `npm run dev`. La vista web se identifica en la barra de estado, permite abrir el repositorio sintético `proyecto-demo` y no tiene acceso al sistema de archivos ni a Git.

## Validar y empaquetar

| Comando | Resultado |
| --- | --- |
| `npm run format` | Aplica Prettier y rustfmt |
| `npm run typecheck` | Analiza TypeScript y componentes Vue con vue-tsc |
| `npm test` | Ejecuta Vitest con Vue y jsdom |
| `npm run check:rust` | Comprueba rustfmt, Clippy y pruebas Rust con archivo de bloqueo |
| `npm run check` | Verifica el formato sin reescribir, tipos y pruebas de ambas capas |
| `npm run build` | Comprueba tipos y genera el frontend en `dist/` |
| `npm run bundle -- --bundles app` | Genera `src-tauri/target/release/bundle/macos/GitKraft.app` en macOS |
| `npm run bundle` | Solicita los formatos predeterminados de la plataforma. Requiere sus herramientas de empaquetado |

La aplicación local se puede abrir con Finder. Este paquete es para pruebas locales. La firma de distribución y la notarización quedan pendientes. Ver [verificación de versiones](distribucion.md).

## Referencia de H0

Se verificó en macOS 27.2.1 arm64 con Node.js 22.23.4, npm 10.9.9, Rust y Cargo 1.100.1, Git 2.47.1, Tauri y API 2.13.0, CLI 2.13.1, Vue 3.5.48, TypeScript 5.9.3 y Vite 8.4.5. Windows y Linux están pendientes de prueba.

Si falla el inicio, comprobar el puerto, las herramientas de compilación y `npm run tauri -- info`. Si solo falla el diagnóstico, comparar la instalación con las rutas admitidas. La aplicación no carga los alias ni el perfil de la terminal. Evitar registrar el entorno completo.
