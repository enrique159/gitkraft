# GitKraft

Cliente gráfico de Git para escritorio con Tauri 2, Rust, Vue 3 y TypeScript.

GitKraft permite abrir o inicializar un repositorio local, revisar sus cambios preparados y pendientes, y recorrer el grafo de commits. Puedes preparar o retirar archivos, configurar una identidad global para GitKraft y crear commits. La aplicación recuerda repositorios recientes por defecto; puedes cambiarlo en Configuración. Selecciona un archivo para ver su diff o un commit para consultar sus padres y archivos.

Desde **Colaboración** puedes gestionar ramas, etiquetas y remotos, obtener cambios, integrarlos por avance directo y publicar. Para clonar, elige **Clonar repositorio** en la pantalla inicial. Para comparar revisiones o buscar en el historial disponible, abre **Historial**.

GitKraft también permite consultar historial y autoría por archivo, rescatar commits desde el reflog, revisar reset soft/mixed/hard y gestionar worktrees limpios. Los atajos para abrir, buscar y confirmar se pueden cambiar en **Configuración**.

## Empezar

Instala los [requisitos de desarrollo](.github/docs/ingenieria/entorno.md) y ejecuta en la raíz del proyecto

```sh
npm ci
npm run desktop
```

De forma predeterminada, usa Cmd + O en macOS o Ctrl + O en Windows y Linux para elegir una carpeta; cambia la combinación en **Configuración**. Confirma la raíz y los metadatos del repositorio en el diálogo de confianza. Usa **Actualizar** para volver a consultar Git. La barra inferior indica qué versión de Git se ha detectado. El tema sigue al sistema hasta que elijas otro en la ventana.

| Comando                           | Función                                             |
| --------------------------------- | --------------------------------------------------- |
| `npm run check`                   | Verificar formato, tipos, pruebas, rustfmt y Clippy |
| `npm run dev`                     | Previsualizar Vue con un repositorio sintético      |
| `npm run bundle -- --bundles app` | Generar la aplicación local en macOS                |

Consulta el [plan de entregas](.github/docs/producto/hitos.md), la [arquitectura](.github/docs/arquitectura/estructura.md) y la [guía para colaborar](AGENTS.md).
